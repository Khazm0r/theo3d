//! A great hall of the far north: rounded staves between carved round posts,
//! ribs like those of a ship below a steep roof, beast heads on the beams,
//! shields and weavings above the benches, and embers along the middle.
use super::openings::Hooks;
use super::*;
mod outside;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const STYLE: Style = Style {
    name: "nordic",
    prefix: "ThNordic",
    arch: "round",
    roof: "pitched",
    windows: "high",
    bay: 0.28,
    columns: 16.,
    thick: [0.03, 0.3, 1.2],
    lamp: ("ffcb98", 1.7),
    materials: r#"mat ThNordicWall 74573a detail=wood age=.3 smooth=40
mat ThNordicPost 3e2c20 detail=wood age=.3 smooth=40
mat ThNordicPlank a8947a detail=wood age=.3 smooth=30 seed=4
mat ThNordicRoof 46362a detail=wood age=.3 smooth=30 seed=9
mat ThNordicCarve b28a58 detail=wood age=.2 smooth=44
mat ThNordicStone 6f6b63 detail=hewn dirt=.4 smooth=24
mat ThNordicIron 454240 detail=metal metal=.6 rough=.52 rust=.3 smooth=40
mat ThNordicRed 77342a detail=wood contrast=.3 age=.4 rough=.88 smooth=40
mat ThNordicBlue 3b5262 detail=wood contrast=.3 age=.4 rough=.88 smooth=40
mat ThNordicEmber 6a2405 detail=oxide frequency=9 contrast=.9 bump=.2 rough=.8 glow=.5,.125,.001
mat ThNordicShingle 5b4a3a detail=wood edges=.3 rough=.86 smooth=20
mat ThNordicSlate 483a2e detail=wood edges=.3 rough=.86 smooth=20 seed=3
mat ThNordicTurf 6d6a3c detail=moss frequency=2.6 contrast=.5 bump=.3 rough=1 smooth=60
mat ThNordicGrass 8a8748 detail=moss frequency=2 contrast=.3 rough=1"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.nordic_doorway(s)),
        facade: Some(|k, s| k.nordic_facade(s)),
        corner: Some(|k, s| k.nordic_corner(s)),
        eaves: Some(|k, s| k.nordic_eaves(s)),
        gable: Some(|k, s| k.nordic_gable(s)),
        roof: Some(|k, s| k.nordic_cover(s)),
        rail: Some(|k, long| k.nordic_banister(long)),
        side: Some(|k, d| k.nordic_side(d)),
        ..Hooks::NONE
    },
};

/// A point of a timber: the way along, the height, then half its depth and
/// half its width there.
type Spine = Vec<[f64; 4]>;

/// Groups of shields: place and size as shares of the radius, then the paint.
const SHIELDS: [[([f64; 3], usize); 3]; 2] = [
    [([-1.1, 0., 1.], 0), ([1.1, 0., 1.], 1), ([0., 1.9, 1.], 2)],
    [
        ([-1.22, -0.3, 0.72], 4),
        ([1.22, -0.3, 0.72], 4),
        ([0., 1.38, 1.25], 3),
    ],
];
/// Weavings: how many teeth, then every band with its lower end as a share of
/// the length and the height of the teeth there.
type Bands = &'static [(&'static str, f64, f64)];
const WEAVINGS: [(usize, Bands); 3] = [
    // Zigzag borders around a row of small diamonds.
    (
        8,
        &[
            ("Red", 0.07, 0.),
            ("Carve", 0.085, 0.),
            ("Blue", 0.17, 1.),
            ("Carve", 0.195, 1.),
            ("Red", 0.37, 1.),
            ("Carve", 0.385, 1.),
            ("Blue", 0.475, 1.),
            ("Carve", 0.525, -1.),
            ("Blue", 0.615, -1.),
            ("Carve", 0.63, -1.),
            ("Red", 0.805, -1.),
            ("Carve", 0.83, -1.),
            ("Blue", 0.915, 0.),
            ("Carve", 0.93, 0.),
            ("Red", 0.985, 1.),
        ],
    ),
    // Two rows of large diamonds on blue.
    (
        3,
        &[
            ("Red", 0.05, 0.),
            ("Carve", 0.065, 0.),
            ("Blue", 0.19, -6.),
            ("Carve", 0.215, -6.),
            ("Red", 0.405, 6.),
            ("Carve", 0.43, 6.),
            ("Blue", 0.62, -6.),
            ("Carve", 0.645, -6.),
            ("Red", 0.835, 6.),
            ("Carve", 0.86, 6.),
            ("Blue", 0.965, 0.),
            ("Carve", 0.98, 0.),
            ("Red", 1., 0.),
        ],
    ),
    // Chevrons.
    (
        2,
        &[
            ("Red", 0.13, 5.),
            ("Carve", 0.15, 5.),
            ("Blue", 0.25, 5.),
            ("Carve", 0.31, 5.),
            ("Red", 0.44, 5.),
            ("Carve", 0.46, 5.),
            ("Blue", 0.56, 5.),
            ("Carve", 0.62, 5.),
            ("Red", 0.75, 5.),
            ("Carve", 0.77, 5.),
            ("Blue", 0.87, 5.),
            ("Carve", 0.92, 5.),
        ],
    ),
];

/// Rounded corners through every point of a coarse line.
fn smooth(line: &[[f64; 4]], n: usize) -> Spine {
    let last = line.len() - 1;
    let mut out = vec![];
    for i in 0..last {
        let [a, b, c, d] = [i.max(1) - 1, i, i + 1, (i + 2).min(last)].map(|k| line[k]);
        for j in 0..n {
            let t = j as f64 / n as f64;
            out.push(std::array::from_fn(|k| {
                let (p, q) = (c[k] - a[k], d[k] - b[k]);
                let r = c[k] - b[k];
                b[k] + t * (0.5 * p + t * (3. * r - p - 0.5 * q + t * (0.5 * (p + q) - 2. * r)))
            }));
        }
    }
    out.push(line[last]);
    out
}
/// The curve that starts from `p` towards `q` and arrives at `r` from there,
/// moved down by `off`.
fn bow([p, q, r]: [[f64; 2]; 3], n: usize, off: f64, half: [f64; 2]) -> Spine {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let way = |a: f64, b: f64| a + t * (b - a);
            let at = |k: usize| way(way(p[k], q[k]), way(q[k], r[k]));
            let run = |k: usize| way(q[k] - p[k], r[k] - q[k]);
            let l = (run(0) * run(0) + run(1) * run(1)).sqrt().max(1e-9);
            [
                at(0) + off * run(1) / l,
                at(1) - off * run(0) / l,
                half[0],
                half[1],
            ]
        })
        .collect()
}
/// A timber along a line in the upright plane through `at` towards `dir`.
/// Its corners are cut by the share `soft` of the thinner side.
fn timber(mat: &str, at: [f64; 3], dir: [f64; 2], line: &[[f64; 4]], soft: f64) -> String {
    let last = line.len() - 1;
    let rings: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, &[u, v, a, b])| {
            let (p, q) = (line[i.max(1) - 1], line[(i + 1).min(last)]);
            let (du, dv) = (q[0] - p[0], q[1] - p[1]);
            let l = (du * du + dv * dv).sqrt().max(1e-9);
            let (nu, nv) = (-dv / l, du / l);
            let c = soft * a.min(b);
            let corners = [
                [a, b - c],
                [a, c - b],
                [a - c, -b],
                [c - a, -b],
                [-a, c - b],
                [-a, b - c],
                [c - a, b],
                [a - c, b],
            ];
            let step = if soft > 0. { 1 } else { 2 };
            corners
                .iter()
                .step_by(step)
                .map(|[k, w]| {
                    let (u, v) = (u + k * nu, v + k * nv);
                    [
                        at[0] + dir[0] * u - dir[1] * w,
                        at[1] + dir[1] * u + dir[0] * w,
                        at[2] + v,
                    ]
                })
                .collect()
        })
        .collect();
    loft(mat, &rings)
}

/// A lying log in front of the staves.
fn log(mat: &str, x: [f64; 2], z: [f64; 2], out: f64) -> String {
    let (mid, a) = (0.5 * (z[0] + z[1]), 0.5 * (z[1] - z[0]));
    let line = x.map(|x| [x, mid, a, out]);
    timber(mat, [0.; 3], [1., 0.], &line, 0.45)
}

/// Carved ribbons that pass over and under each other.
struct Braid {
    strands: usize,
    waves: usize,
    /// Half the height of the band, then width and relief of one ribbon.
    half: f64,
    width: f64,
    relief: f64,
    /// Steps per wave.
    fine: usize,
}
/// `place` takes the way along the band, across it and out of the wood.
fn braid(
    mat: &str,
    b: &Braid,
    length: f64,
    closed: bool,
    place: &dyn Fn(f64, f64, f64) -> [f64; 3],
) -> String {
    let n = b.waves * b.fine;
    let mut s = String::new();
    for k in 0..b.strands {
        let rings: Vec<_> = (0..n + usize::from(!closed))
            .map(|i| {
                let t = i as f64 / n as f64;
                let turn = TAU * (b.waves as f64 * t + k as f64 / b.strands as f64);
                let (sin, cos) = libm::sincos(turn);
                // Two ribbons meet at the middle of the band, three beside it.
                let over = if b.strands == 2 { cos } else { 2. * sin * cos };
                let slope = b.half * cos * TAU * b.waves as f64 / length;
                let l = (1. + slope * slope).sqrt();
                let (x, y) = (t * length, b.half * sin);
                let top = b.relief * (1. + 0.45 * over);
                [
                    (-0.5, -b.relief),
                    (-0.34, top),
                    (0.34, top),
                    (0.5, -b.relief),
                ]
                .map(|(w, out)| {
                    let w = w * b.width;
                    place(x - w * slope / l, y + w / l, out)
                })
                .to_vec()
            })
            .collect();
        s += &if closed {
            loft(mat, &rings).replace('\n', " caps=closed\n")
        } else {
            loft(mat, &rings)
        };
    }
    s
}
/// Points and directions along an open line in X and Z.
fn along(line: Vec<[f64; 2]>) -> (f64, impl Fn(f64, f64) -> [f64; 2]) {
    let mut way = vec![0.];
    for p in line.windows(2) {
        let (x, z) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        way.push(way[way.len() - 1] + (x * x + z * z).sqrt());
    }
    let last = line.len() - 1;
    let length = way[last];
    let normal = move |i: usize| {
        let (p, q) = (line[i.max(1) - 1], line[(i + 1).min(last)]);
        let (x, z) = (q[0] - p[0], q[1] - p[1]);
        let l = (x * x + z * z).sqrt();
        (line[i], [-z / l, x / l])
    };
    (length, move |s: f64, out: f64| {
        let i = way.iter().rposition(|w| *w <= s).unwrap_or(0).min(last - 1);
        let t = (s - way[i]) / (way[i + 1] - way[i]);
        let ((p, a), (q, b)) = (normal(i), normal(i + 1));
        std::array::from_fn(|k| p[k] + t * (q[k] - p[k]) + out * (a[k] + t * (b[k] - a[k])))
    })
}

impl Kit<'_> {
    pub(super) fn nordic(&mut self) {
        let [width, depth, height] = self.size;
        let (bay, t, half) = (self.bay, self.thick, self.half);
        let [wall, post, plank, roof, carve, stone] =
            ["Wall", "Post", "Plank", "Roof", "Carve", "Stone"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let deep = (0.03 * width).clamp(0.14, 0.9).min(0.08 * height);
        // The wood of a steep roof, or beams below round poles.
        match self.roof {
            "beams" => {
                self.top = height + deep;
                self.ceiling = height + deep;
            }
            "pitched" => {
                self.top = height + deep;
                // As steep as a plan still accepts for a room of this height.
                let rise = ((0.32 * height - deep) / 0.84).min(0.44 * width);
                self.ceiling = self.top + rise;
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);
        let ridge = self.ceiling;
        let slope = (ridge - top) / (half[0] + t);

        // Rounded staves between a sill, a rail below the windows and a plate
        // with ribbons.
        let p = (0.085 * bay)
            .min(0.04 * width)
            .min(0.05 * height)
            .clamp(0.08, 0.6);
        let relief = if fine {
            (0.008 * height).clamp(0.03, 0.12)
        } else {
            0.
        };
        let stave = (0.034 * height).clamp(0.2, 0.9);
        let foot = (0.035 * height).clamp(0.14, 0.4);
        let band = (0.05 * height).clamp(0.14, 0.9);
        let hole = self.window(0.4 * bay, 0.2, 0.77);
        let mut body = self.wall(&wall, bay, top, [relief, t], hole, 0.);
        let rim = (0.05 * bay).min(0.03 * height).clamp(0.05, 0.4);
        // Shields and weavings share the wall between bench and rail.
        let crown = self.crown(0.);
        let r = (0.04 * crown)
            .min(0.1 * bay)
            .clamp(0.12, 0.034 * width.max(8.));
        // What stands free between the walls, or between the columns.
        let row = if self.columns > 0 { self.aisle } else { 0. };
        let seat = (0.04 * width).min(0.62);
        // Benches leave a way behind the columns.
        let bench = fine && seat >= 0.28 && half[0] - seat - row - 1.5 * r >= 0.9;
        let low = if bench { 1. } else { (0.3 * free).min(1.2) };
        let high = hole.map_or(0.66 * free, |o| o.sill - 1.6 * rim);
        if fine {
            let mats = [&*wall, &*wall, &*wall, &*post];
            let cut = hole.map(|h| (h, 0.5 * rim));
            let mut s =
                self.nordic_staves(&mats, [0., bay], &|_| [0.5 * foot, top], cut, stave, relief);
            body += &log(&post, [0., bay], [0., foot], 0.7 * p);
            if high > low {
                body += &log(&post, [0., bay], [high - 0.1 * p, high + 0.7 * p], 0.5 * p);
            }
            s += &self.nordic_plate([0., bay], [free - band, free], 0.55 * p);
            if let Some(o) = hole {
                s += &self.frame(&carve, o, -0.02, rim + 0.01, [-0.35 * p, t + 0.03]);
                s += &block(
                    &carve,
                    [o.mid - o.half - 1.5 * rim, -0.55 * p, o.sill - 0.8 * rim],
                    [o.mid + o.half + 1.5 * rim, t + 0.05, o.sill + 0.005],
                );
                s += &self.nordic_mullions(&post, o, 0.5 * t);
            }
            if bench {
                let x = [1.02 * p, bay - 1.02 * p];
                let [solid, trim] = self.nordic_bench(x, seat);
                body += &solid;
                s += &trim;
            }
            if self.roof == "pitched" {
                s += &self.nordic_rafters(&post, ridge, slope);
            }
            self.model("Staves", false, &s);
            self.sides("Staves");
        }
        self.model("Bay", true, &body);
        self.sides("Bay");
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.5 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }

        // Thick round posts with carved bands between the bays.
        let tall = if self.roof == "open" {
            1.1 * free
        } else {
            free
        };
        // Ribs leave the posts above the upper band.
        let reach = (0.09 * width).min(0.2 * free);
        let spring = match self.roof {
            "pitched" if self.columns > 0 => {
                height - (0.28 * height).min(1.5 * (half[0] - self.aisle))
            }
            "pitched" => height - (0.34 * height).min(1.6 * half[0]),
            "beams" | "flat" => free - 1.6 * reach,
            _ => free,
        };
        let arc = [0.97 * PI, 2.03 * PI];
        let body = self.nordic_pole([0., -0.12 * p, 0.], p, tall, spring, arc);
        self.nordic_solid("Post", 1, &body);
        self.posts("Post");
        self.nordic_ends(relief, stave, foot, band, p, slope);

        // Flagstones in the middle, broad planks across at the sides.
        self.slab(&stone);
        let lane = 0.19 * width;
        if fine {
            let n = (bay / 0.42).round().clamp(2., 24.) as usize;
            let step = bay / n as f64;
            let g = (0.012 * step).max(0.004);
            let mut s = String::new();
            for i in 0..n {
                let y = [i as f64 * step + g, (i + 1) as f64 * step - g];
                for side in [-1., 1.] {
                    let x = [side * lane, side * half[0]];
                    let z = -0.004 * self.rng.unit();
                    s += &block(
                        &plank,
                        [x[0].min(x[1]), y[0], -0.1],
                        [x[0].max(x[1]), y[1], z],
                    );
                }
            }
            let slab = (width / 14.).clamp(0.4, 2.4);
            let nx = (2. * lane / slab).round().clamp(1., 12.) as usize;
            let ny = (bay / slab).round().clamp(1., 12.) as usize;
            s += &format!(
                "  paving {stone} {nx} {ny} {} joint=.02 chip=.018 wear=.3 at={}\n",
                show([2. * lane / nx as f64, bay / ny as f64, 0.12]),
                show([-lane, 0., -0.003])
            );
            for x in [-lane, lane] {
                let w = (0.006 * width).clamp(0.03, 0.12);
                s += &block(&post, [x - w, 0., -0.1], [x + w, bay, 0.012]);
            }
            self.model("Paving", false, &s);
            self.bays("Paving", 0., 0.);
        }
        // Fires stay off the way from door to door and leave room to walk
        // around them, behind the entrance and before the high seat as well.
        let fire = (0.036 * width).clamp(0.24, 1.1);
        let x = if self.doors > 1 {
            (0.85 + fire).max(0.5 * lane)
        } else {
            0.
        };
        let side = if self.columns > 0 {
            row - 1.5 * r
        } else {
            half[0] - (1.5 * p).max(if bench { seat + 0.02 } else { 0. })
        };
        let fits = x + fire <= lane && side - x - fire >= if x > 0. { 0.9 } else { 1.2 };
        let far = match self.nordic_dais() {
            Some([deep, tread, ..]) => deep + tread + 0.9,
            None if self.doors > 1 => 3.,
            None => 0.9,
        };
        let fires: Vec<_> = (0..self.bays)
            .map(|i| i as f64 * bay)
            .filter(|y| fits && y + 0.14 * bay >= 3. && y + 0.86 * bay <= depth - far)
            .collect();
        if fine && !fires.is_empty() {
            let body = self.nordic_hearth(fire);
            self.nordic_solid("Hearth", 1, &body);
            let y = fires[0] - half[1];
            let rows = if x > 0. { vec![-x, x] } else { vec![0.] };
            for x in rows {
                self.text += &self.site.row("Hearth", fires.len(), x, y, bay, 0.);
            }
        }

        let lie = 2.2 * r;
        if self.columns > 0 {
            let body = self.nordic_pole([0.; 3], r, crown - lie, crown, [0., TAU]);
            self.nordic_solid("Column", 1, &body);
            let mut s = block(&post, [-0.85 * r, 0., crown - lie], [0.85 * r, bay, crown]);
            if fine {
                let b = self.nordic_braid_for(0.3 * lie, bay, 3);
                for side in [-1., 1.] {
                    s += &braid(&carve, &b, bay, false, &|x, v, out| {
                        [side * (0.85 * r + out), x, crown - 0.5 * lie + v]
                    });
                }
            }
            self.nordic_solid("Beam", 1, &s);
            for x in [-self.aisle, self.aisle] {
                self.lines("Column", x, 0.);
                self.bays("Beam", x, 0.);
            }
        }
        let s = self.nordic_truss(p, [r, lie], slope, [spring, reach]);
        if self.model("Truss", false, &s) {
            self.lines("Truss", 0., 0.);
        }

        match self.roof {
            "beams" => {
                let s = self.nordic_poles(top);
                self.model("Roof", false, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&wall, top + 0.02, top + 0.2);
            }
            "pitched" => self.nordic_roof(slope),
            "vault" => self.nordic_hull(),
            "flat" => {
                let (out, cover) = (half[0] + t, (0.02 * width).clamp(0.2, 1.));
                let back = height + cover;
                let n = (2. * out / (1.2 * stave)).round().clamp(4., 80.) as usize;
                let n = if fine { n } else { 1 };
                // Every second board lies a little higher.
                let s: String = (0..n)
                    .map(|i| {
                        let x = [i, i + 1].map(|k| 2. * out * k as f64 / n as f64 - out);
                        let z = height + 0.05 * stave * (i % 2) as f64;
                        block(&roof, [x[0], 0., z], [x[1], bay, back])
                    })
                    .collect();
                self.nordic_solid("Roof", 1, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&roof, height, back);
            }
            _ => self.nordic_stakes(stave),
        }
        if let Some(place) = self.nordic_dais() {
            self.nordic_seat(place);
        }
        if fine {
            self.nordic_wall_pieces(p, [low, high]);
        }
        let body = self.nordic_wheel();
        self.fixtures(&body);
    }

    /// Solid shapes with a fixed number of boxes, so that carvings on them do
    /// not add any.
    fn nordic_solid(&mut self, part: &str, boxes: usize, body: &str) {
        let id = &self.site.id;
        let text = format!("model {id}{part} colliders={boxes}\n{body}end\n");
        self.models.push((format!("{id}{part}"), text));
    }
    /// A band whose ribbons continue from one copy to the next.
    fn nordic_braid_for(&self, half: f64, length: f64, strands: usize) -> Braid {
        // A building has many of them, so they are calmer there.
        let calm = if self.housed() { 1.4 } else { 1. };
        Braid {
            strands,
            waves: (length / (calm * 6.4 * half)).round().clamp(1., 24.) as usize,
            half,
            width: 0.62 * half,
            relief: 0.17 * half,
            fine: if self.housed() {
                6
            } else {
                self.q.pick(6, 9, 16)
            },
        }
    }
    /// Upright boards with a round face, up to any outline and around an
    /// opening.
    fn nordic_staves(
        &mut self,
        mats: &[&str],
        [start, end]: [f64; 2],
        z: &dyn Fn(f64) -> [f64; 2],
        hole: Option<(Hole, f64)>,
        width: f64,
        relief: f64,
    ) -> String {
        let n = ((end - start) / width).round().max(1.) as usize;
        let step = (end - start) / n as f64;
        // Wide walls join several boards to keep the number of parts low.
        let group = n.div_ceil(60);
        let arch = hole.map_or(vec![], |(o, off)| o.curve(24, off));
        let above = |x: f64| {
            let i = arch.iter().rposition(|p| p[0] <= x).unwrap_or(0);
            let (p, q) = (arch[i], arch[(i + 1).min(arch.len() - 1)]);
            let t = if q[0] > p[0] {
                (x - p[0]) / (q[0] - p[0])
            } else {
                0.
            };
            p[1] + t * (q[1] - p[1])
        };
        let edges = hole.map_or([end; 2], |(o, off)| {
            [-1., 1.].map(|k| o.mid + k * (o.half + off))
        });
        let few = self.housed();
        let mut s = String::new();
        for i in (0..n).step_by(group) {
            let mat = mats[(self.rng.unit() * mats.len() as f64) as usize % mats.len()];
            let lift = 0.3 * relief * self.rng.unit();
            let face = |x: f64| {
                let u = 2. * ((x - start) / step).fract() - 1.;
                lift + (relief - lift) * (1. - (1. - u * u).max(0.).sqrt())
            };
            let mut xs = vec![];
            for k in i..(i + group).min(n) {
                let bends: &[f64] = if few {
                    &[0.004, 0.18, 0.5, 0.82, 0.996]
                } else {
                    &[0.004, 0.08, 0.26, 0.5, 0.74, 0.92, 0.996]
                };
                xs.extend(bends.iter().map(|u| start + (k as f64 + u) * step));
            }
            let (from, to) = (xs[0], xs[xs.len() - 1]);
            let mut parts = vec![];
            for [a, b] in [[from, edges[0]], [edges[1], to]] {
                parts.push([a.max(from), b.min(to), 0.]);
            }
            if let Some((o, _)) = hole {
                let [a, b] = [edges[0].max(from), edges[1].min(to)];
                parts.push([a, b, 1.]);
                if o.sill > 0. {
                    parts.push([a, b, -1.]);
                }
            }
            for [a, b, side] in parts {
                if b - a < 0.01 {
                    continue;
                }
                let mut line = vec![a];
                line.extend(
                    xs.iter()
                        .copied()
                        .filter(|x| *x > a + 4e-3 && *x < b - 4e-3),
                );
                line.push(b);
                let rings: Vec<_> = line
                    .iter()
                    .map(|&x| {
                        let [mut lo, mut hi] = z(x);
                        if side > 0. {
                            lo = above(x).min(hi - 0.01);
                        } else if side < 0. {
                            hi = hole.map_or(hi, |(o, off)| o.sill - off);
                        }
                        let (y, back) = (face(x), relief + 0.03);
                        vec![[x, y, lo], [x, y, hi], [x, back, hi], [x, back, lo]]
                    })
                    .collect();
                s += &loft(mat, &rings);
            }
        }
        s
    }
    /// The upper plate of a wall, with ribbons between two light edges.
    fn nordic_plate(&self, [start, end]: [f64; 2], z: [f64; 2], out: f64) -> String {
        let [post, carve] = ["Post", "Carve"].map(|r| self.mat(r));
        let a = z[1] - z[0];
        let mut s = block(&post, [start, -out, z[0]], [end, 0.04, z[1]]);
        for z in [z[0] - 0.02 * a, z[1] - 0.14 * a] {
            s += &block(&carve, [start, -1.25 * out, z], [end, 0.03, z + 0.12 * a]);
        }
        // A ribbon needs room for its bends.
        if end - start < 1.25 * a {
            return s;
        }
        let strands = if self.housed() { 2 } else { 3 };
        let mut b = self.nordic_braid_for(0.25 * a, end - start, strands);
        let mut long = end - start;
        // The many plates of a building repeat one wave, which is much shorter.
        let waves = b.waves;
        if self.housed() && waves > 1 {
            long /= waves as f64;
            b.waves = 1;
        }
        let t = braid(&carve, &b, long, false, &|x, v, k| {
            [start + x, -out - k, 0.5 * (z[0] + z[1]) + v - 0.02 * a]
        });
        if waves == b.waves {
            return s + &t;
        }
        for line in t.lines() {
            s += &format!("{line} repeat={waves} by={},0,0\n", neat(long));
        }
        s
    }
    /// Turned bars that divide a window, in rows if it is tall.
    fn nordic_mullions(&self, mat: &str, o: Hole, y: f64) -> String {
        let tall = o.top() - o.sill;
        let rows = (tall / (3. * o.half)).round().clamp(1., 5.) as usize;
        // Two uprights or more behind level bars, so that they form a lattice.
        let least = if rows > 1 { 3 } else { 2 };
        let n = ((2. * o.half / (0.62 * tall)).round() as usize).clamp(least, 4);
        let r = (0.17 * o.half / n as f64).clamp(0.016, 0.12);
        let arch = o.curve(24, 0.);
        let level = |k: usize| o.sill + tall * k as f64 / rows as f64;
        let mut s = String::new();
        for k in 1..rows {
            let (z, a) = (level(k), o.reach(level(k), 0.02));
            s += &block(
                mat,
                [o.mid - a, y - 1.3 * r, z - 1.2 * r],
                [o.mid + a, y + 1.3 * r, z + 1.2 * r],
            );
        }
        for i in 1..n {
            let x = o.mid - o.half + 2. * o.half * i as f64 / n as f64;
            let end = arch
                .windows(2)
                .find(|p| p[0][0] <= x + 1e-9 && x <= p[1][0] + 1e-9)
                .map_or(o.spring, |p| p[0][1].max(p[1][1]));
            let h = end + 0.04 - o.sill;
            let line = [
                [1.5, 0.05],
                [0.8, 0.09],
                [1.2, 0.48],
                [0.8, 0.87],
                [1.5, 0.92],
            ];
            let mut profile = vec![[0.003, 0.], [1.5 * r, 0.]];
            profile.extend(line.map(|[k, f]| [k * r, f * h]));
            profile.extend([[1.5 * r, h], [0.003, h]]);
            let at = [x, y, o.sill - 0.01];
            s += &lathe(mat, at, &profile, self.q.pick(6, 8, 14));
        }
        s
    }
    /// A closed bench along the wall in two solid blocks, then its light edge
    /// and uprights.
    fn nordic_bench(&self, x: [f64; 2], seat: f64) -> [String; 2] {
        let [plank, post, carve] = ["Plank", "Post", "Carve"].map(|r| self.mat(r));
        let z = 0.46;
        let solid = block(&plank, [x[0], -seat, z - 0.07], [x[1], 0.02, z])
            + &block(
                &post,
                [x[0] + 0.04, 0.09 - seat, 0.],
                [x[1] - 0.04, 0.02, z - 0.06],
            );
        let mut trim = block(
            &carve,
            [x[0] - 0.006, -seat - 0.018, z - 0.1],
            [x[1] + 0.006, -seat + 0.02, z - 0.012],
        );
        let n = ((x[1] - x[0]) / 1.5).round().clamp(1., 8.) as usize;
        for i in 0..=n {
            let c = x[0] + 0.12 + (x[1] - x[0] - 0.24) * i as f64 / n as f64;
            trim += &block(
                &post,
                [c - 0.05, 0.04 - seat, 0.],
                [c + 0.05, 0.12 - seat, z - 0.06],
            );
        }
        [solid, trim]
    }
    /// Common rafters and purlins of one side, seen from its wall.
    fn nordic_rafters(&self, mat: &str, ridge: f64, slope: f64) -> String {
        let (half, bay, out) = (self.half[0], self.bay, self.half[0] + self.thick);
        let r = (0.008 * self.size[0]).clamp(0.035, 0.18);
        let level = |x: f64| ridge - slope * x;
        let mut s = String::new();
        let n = (bay / (0.09 * self.size[0]).clamp(0.7, 1.9))
            .round()
            .clamp(2., 6.) as usize;
        for i in 0..n {
            let x = (i as f64 + 0.5) * bay / n as f64;
            let line = [
                [0., level(out) - 0.4 * r, 1.2 * r, r],
                [out, level(0.) - 0.4 * r, 1.2 * r, r],
            ];
            s += &timber(mat, [x, out - half, 0.], [0., -1.], &line, 0.);
        }
        for f in [0.36, 0.7] {
            let x = f * out;
            let z = level(x) - 1.2 * r;
            s += &block(
                mat,
                [0., x - half - 1.5 * r, z - 3.4 * r],
                [bay, x - half + 1.5 * r, z],
            );
        }
        s
    }
    /// A round post with a stone foot, collars and carved bands. `arc` are the
    /// angles at which the bands can be seen.
    fn nordic_pole(&self, at: [f64; 3], r: f64, h: f64, spring: f64, arc: [f64; 2]) -> String {
        let [post, carve, stone] = ["Post", "Carve", "Stone"].map(|r| self.mat(r));
        let whole = arc[1] == TAU;
        let sides = if self.housed() {
            14
        } else {
            self.q.pick(10, 18, 32)
        };
        let base = (0.9 * r).min(0.1 * h);
        let head = (1.6 * r).min(0.12 * h);
        let up = h - head;
        // Slightly fuller in the lower third, like the trunk it was.
        let mut line = vec![
            [0.04 * r, 0.5 * base],
            [1.16 * r, 0.5 * base],
            [1.16 * r, base],
            [r, 1.3 * base],
            [1.03 * r, 0.36 * h],
            [0.93 * r, up],
        ];
        line.extend([
            [1.1 * r, up + 0.12 * head],
            [1.22 * r, up + 0.55 * head],
            [1.22 * r, h],
            [0.04 * r, h],
        ]);
        let mut s = lathe(&post, at, &line, sides);
        // A square stone, so that its box blocks no floor that looks free.
        let ring = |z: f64, a: f64| {
            let b = 0.8 * a;
            [
                [a, b],
                [b, a],
                [-b, a],
                [-a, b],
                [-a, -b],
                [-b, -a],
                [b, -a],
                [a, -b],
            ]
            .map(|[x, y]| [at[0] + x, at[1] + y, at[2] + z])
            .to_vec()
        };
        let foot = [(0., 1.5), (0.42, 1.5), (0.6, 1.3)].map(|(z, a)| ring(z * base, a * r));
        s += &loft(&stone, &foot);
        if self.q == Quality::Blockout {
            return s;
        }
        // Light collars frame each band of ribbons.
        let tall = (1.5 * r).min(0.09 * h);
        let upper = (up - 0.62 * tall).min(spring - 0.4 * tall);
        for (z, k) in [(0.24 * h.min(9.), 1.02), (upper, 0.96)] {
            let r = k * r;
            for z in [z - 0.56 * tall, z + 0.56 * tall] {
                let k = 0.055 * tall;
                let line = [
                    [0.5 * r, -k],
                    [1.07 * r, -k],
                    [1.12 * r, 0.],
                    [1.07 * r, k],
                    [0.5 * r, k],
                ];
                s += &lathe(&carve, [at[0], at[1], at[2] + z], &line, sides);
            }
            let length = (arc[1] - arc[0]) * r;
            let b = self.nordic_braid_for(0.36 * tall, length, 3);
            s += &braid(&carve, &b, length, whole, &|x, v, out| {
                let (sin, cos) = libm::sincos(arc[0] + x / r);
                let r = r + out;
                [at[0] + r * cos, at[1] + r * sin, at[2] + z + v]
            });
        }
        s
    }
    /// A carved beast head on a neck that rises from the end of a beam.
    fn nordic_head(&self, at: [f64; 3], dir: [f64; 2], s: f64) -> String {
        let [post, carve, iron] = ["Post", "Carve", "Iron"].map(|r| self.mat(r));
        let n = if self.housed() {
            self.few(2)
        } else {
            self.q.pick(1, 2, 4)
        };
        let part = |mat: &str, n: usize, line: &[[f64; 4]]| {
            let line: Vec<_> = line.iter().map(|p| p.map(|v| v * s)).collect();
            timber(mat, at, dir, &smooth(&line, n), 0.55)
        };
        // Neck and snout in one piece, whose tip curls up.
        let mut t = part(
            &carve,
            n,
            &[
                [-0.3, 0., 0.3, 0.2],
                [0.2, 0.03, 0.31, 0.21],
                [0.62, 0.2, 0.29, 0.2],
                [0.86, 0.56, 0.25, 0.18],
                [0.9, 0.95, 0.23, 0.18],
                [1.02, 1.3, 0.27, 0.22],
                [1.34, 1.5, 0.27, 0.23],
                [1.72, 1.44, 0.17, 0.17],
                [2.1, 1.36, 0.13, 0.14],
                [2.38, 1.44, 0.11, 0.12],
                [2.42, 1.64, 0.07, 0.08],
                [2.28, 1.72, 0.03, 0.05],
            ],
        );
        if self.q == Quality::Blockout {
            return t;
        }
        // An open jaw, and a crest that curls back over dark spines.
        t += &part(
            &carve,
            n,
            &[
                [1.02, 1.16, 0.13, 0.15],
                [1.36, 0.98, 0.11, 0.13],
                [1.72, 0.86, 0.08, 0.1],
                [1.98, 0.88, 0.055, 0.08],
                [2.08, 1., 0.03, 0.05],
            ],
        );
        t += &part(
            &carve,
            n,
            &[
                [1.3, 1.62, 0.13, 0.1],
                [1.06, 1.82, 0.11, 0.08],
                [0.74, 1.86, 0.08, 0.06],
                [0.52, 1.7, 0.05, 0.045],
                [0.6, 1.52, 0.02, 0.03],
            ],
        );
        for [u, v] in [[0.3, 0.3], [0.52, 0.5], [0.62, 0.78], [0.64, 1.08]] {
            t += &part(
                &post,
                1,
                &[
                    [u + 0.06, v - 0.06, 0.13, 0.06],
                    [u - 0.12, v + 0.16, 0.08, 0.045],
                    [u - 0.2, v + 0.34, 0.02, 0.02],
                ],
            );
        }
        for side in [-1., 1.] {
            let (u, w) = (1.4 * s, side * 0.2 * s);
            t += &format!(
                "  orb {iron} {} {} sides={}\n",
                show([
                    at[0] + dir[0] * u - dir[1] * w,
                    at[1] + dir[1] * u + dir[0] * w,
                    at[2] + 1.58 * s
                ]),
                show([0.075 * s; 3]),
                self.q.pick(6, 6, 12)
            );
        }
        t
    }
    /// Everything on a line between two bays: ribs, beams and their heads.
    fn nordic_truss(
        &mut self,
        p: f64,
        [r, lie]: [f64; 2],
        slope: f64,
        [spring, reach]: [f64; 2],
    ) -> String {
        let [width, _, height] = self.size;
        let half = self.half[0];
        let [post, carve] = ["Post", "Carve"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let n = self.q.pick(5, 10, 20);
        let free = self.top.min(height);
        let rows = self.columns > 0;
        let k = (0.012 * width).clamp(0.06, 0.4).min(0.5 * p);
        let mut s = String::new();
        // A rib and its light inner edge.
        let rib = |side: f64, line: [[f64; 2]; 3], k: f64| {
            let line = line.map(|[x, z]| [half - x, z]);
            let (at, dir) = ([side * half, 0., 0.], [-side, 0.]);
            let mut s = timber(&post, at, dir, &bow(line, n, 0., [1.25 * k, k]), 0.);
            if fine {
                let edge = bow(line, n, 1.3 * k, [0.3 * k, 0.55 * k]);
                s += &timber(&carve, at, dir, &edge, 0.);
            }
            s
        };
        let size = (0.055 * width).min(0.09 * height).clamp(0.14, 1.5);
        if self.roof == "pitched" {
            let (ridge, deep) = (self.ceiling, self.top - height);
            let under = |x: f64| ridge - slope * x - 2.6 * k;
            let mid = 0.5 * (height + self.top);
            // Ribs rise from the walls or the columns and meet at the ridge.
            let (from, start) = if rows {
                (self.aisle, self.top)
            } else {
                (half - 0.12 * p, spring)
            };
            // Below a flat roof they lean, since the bend would be too sharp.
            let lean = from - (0.3 * from + start - under(from)).max(0.);
            let bend = [lean, under(lean).max(start)];
            let line = [[from, start], bend, [0., under(0.)]];
            // The beams end inside the ribs, so that their heads stay free.
            let tip = bow(line, 24, 0., [0.; 2])
                .iter()
                .find(|p| !rows && p[1] > mid + 1.4 * size)
                .map_or(from - 0.05 * width, |p| p[0])
                .clamp(2.7 * size, from - 0.05 * width);
            for side in [-1., 1.] {
                s += &rib(side, line, k);
                let line = [
                    [0., 0., 0.5 * deep, 0.8 * k],
                    [half + 0.1 - tip, 0., 0.5 * deep, 0.8 * k],
                ];
                s += &timber(
                    &post,
                    [side * (half + 0.1), 0., mid],
                    [-side, 0.],
                    &line,
                    0.,
                );
                s += &self.nordic_head([side * tip, 0., mid], [-side, 0.], size);
                // Crossed timbers from slope to slope.
                let (a, b) = (0.8 * from, 0.24 * from);
                let y = side * 0.3 * k;
                let line = [
                    [0., under(a) + k, 0.8 * k, 0.55 * k],
                    [a + b, under(b) + k, 0.8 * k, 0.55 * k],
                ];
                s += &timber(&post, [side * a, y, 0.], [-side, 0.], &line, 0.);
                if rows {
                    let x = half - 0.12 * p;
                    let end = [half - 0.6 * (half - from), height + 0.2 * deep];
                    s += &rib(side, [[x, spring], [x, height], end], 0.8 * k);
                }
            }
        } else {
            if self.roof == "beams" {
                let z = [height, self.top];
                s += &block(
                    &post,
                    [-half - 0.1, -1.1 * k, z[0]],
                    [half + 0.1, 1.1 * k, z[1] + 0.02],
                );
                if fine {
                    let a = z[1] - z[0];
                    let b = self.nordic_braid_for(0.24 * a, width, 2);
                    for y in [-1., 1.] {
                        s += &braid(&carve, &b, width, false, &|x, v, out| {
                            [x - half, y * (1.1 * k + out), z[0] + 0.46 * a + v]
                        });
                    }
                }
            }
            if self.roof == "vault" {
                let m = 2 * n;
                let hull = |out: f64, h: f64, w: f64| -> Spine {
                    (0..=m)
                        .map(|i| {
                            let (a, b) = libm::sincos(PI * i as f64 / m as f64);
                            let z = self.top + (self.rise - out) * a;
                            [half - (half - out) * b, z, h, w]
                        })
                        .collect()
                };
                let at = [-half, 0., 0.];
                s += &timber(&post, at, [1., 0.], &hull(0.9 * k, 1.25 * k, k), 0.);
                if fine {
                    s += &timber(&carve, at, [1., 0.], &hull(2.2 * k, 0.3 * k, 0.55 * k), 0.);
                }
            }
            if matches!(self.roof, "beams" | "flat") {
                // Short ribs carry the ceiling.
                let x = half - 0.12 * p;
                let line = [
                    [x, spring],
                    [x, free - 0.1 * reach],
                    [x - reach, free + 0.2 * k],
                ];
                s += &(rib(-1., line, 0.8 * k) + &rib(1., line, 0.8 * k));
            }
            // Heads look out below the ceiling, but not at eye level.
            let size = size.min(0.1 * free);
            let (x, z) = if rows {
                (self.aisle - 0.5 * r, self.crown(0.) - lie - 1.9 * size)
            } else {
                (half - 0.8 * p, free - 2.3 * size)
            };
            if z > 1.95 + 0.3 * size {
                for side in [-1., 1.] {
                    s += &self.nordic_head([side * x, 0., z], [-side, 0.], size);
                }
            }
        }
        if rows {
            // Curved braces along the row.
            let up = self.crown(0.) - lie;
            let reach = (0.3 * self.bay).min(0.2 * up);
            for x in [-self.aisle, self.aisle] {
                for y in [-1., 1.] {
                    let line = [
                        [0.6 * r, up - 1.2 * reach],
                        [0.7 * r, up - 0.1 * reach],
                        [reach, up + 0.2 * k],
                    ];
                    let line = bow(line, n, 0., [0.9 * k, 0.8 * k]);
                    s += &timber(&post, [x, 0., 0.], [0., y], &line, 0.);
                }
            }
        }
        s
    }
    /// How far a steep roof reaches over the walls.
    fn nordic_eave(&self) -> f64 {
        // The roof of a building has eaves of its own.
        if self.housed() {
            return 0.;
        }
        (0.035 * self.size[0] + 0.12).min(self.overhang)
    }
    /// Overlapping boards on two steep slopes, and both gables.
    fn nordic_roof(&mut self, slope: f64) {
        let [width, _, _] = self.size;
        let [wall, roof, post] = ["Wall", "Roof", "Post"].map(|r| self.mat(r));
        let (top, ridge, t) = (self.top, self.ceiling, self.thick);
        let out = self.half[0] + t;
        let cover = (0.012 * width).clamp(0.08, 0.36);
        let eave = self.nordic_eave();
        let lap = if self.q == Quality::Blockout {
            0.
        } else {
            0.2 * cover
        };
        // Several boards share one part, so that its box follows the slope.
        let shell = |y: [f64; 2], parts: usize, boards: usize, lap: f64| {
            let mut s = String::new();
            for side in [-1., 1.] {
                let ring = |x: f64, sink: f64| {
                    let z = ridge - slope * x - 0.004;
                    vec![
                        [side * x, y[0], z - sink],
                        [side * x, y[1], z - sink],
                        [side * x, y[1], z + cover],
                        [side * x, y[0], z + cover],
                    ]
                };
                for i in 0..parts {
                    let at = |k: usize| out * (i * boards + k) as f64 / (parts * boards) as f64;
                    let mut rings = vec![];
                    for k in 0..boards {
                        rings.push(ring(at(k), 0.));
                        let end = if k + 1 < boards { -0.004 } else { 0.004 };
                        rings.push(ring(at(k + 1) + end, lap));
                    }
                    s += &loft(&roof, &rings);
                }
                s += &loft(&roof, &[ring(out - 0.01, 0.), ring(out + eave, 0.)]);
            }
            s
        };
        let bay = self.bay;
        let n = (out * (1. + slope * slope).sqrt() / 0.4).round();
        let boards = if lap > 0. {
            (n / 4.).round().clamp(1., 12.) as usize
        } else {
            1
        };
        let mut s = shell([0., bay], 4, boards, lap);
        let k = (0.014 * width).clamp(0.06, 0.4);
        s += &block(&post, [-k, 0., ridge - 3. * k], [k, bay, ridge - 0.5 * k]);
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
        let outline = [[0., top], [out, ridge], [2. * out, top]];
        let mut s = plate(&wall, &outline, [0., t]);
        s += &shell([-0.01, t + 0.5 * eave], 1, 1, 0.)
            .lines()
            .map(|l| format!("{l} at={}\n", show([out, 0., 0.])))
            .collect::<String>();
        self.nordic_solid("Gable", 5, &s);
        self.end("Gable", true);
        self.end("Gable", false);
    }
    /// A vault of overlapping planks like the hull of a ship turned over.
    fn nordic_hull(&mut self) {
        let roof = self.mat("Roof");
        let n = self.q.pick(8, 16, 24);
        let (half, spring, rise) = (self.half[0], self.top, self.rise);
        let t = self.thick.min(0.6);
        let lap = if self.q == Quality::Blockout {
            0.
        } else {
            (0.004 * self.size[0]).clamp(0.015, 0.1)
        };
        let mut s = String::new();
        for i in 0..n {
            // The lower edge of each plank lies over the one below.
            let left = 2 * i < n;
            let sink = [if left { -lap } else { 0. }, if left { 0. } else { -lap }];
            let at = |j: usize, k: f64, y: f64| {
                let (a, b) = libm::sincos(PI * (i + j) as f64 / n as f64);
                [-(half + k) * b, y, spring + (rise + k) * a]
            };
            let ring = |y| {
                vec![
                    at(0, sink[0], y),
                    at(0, t, y),
                    at(1, t, y),
                    at(1, sink[1], y),
                ]
            };
            s += &loft(&roof, &[ring(0.), ring(self.bay)]);
        }
        self.model("Roof", true, &s);
        self.bays("Roof", 0., 0.);
    }
    /// A ceiling of round poles on the beams.
    fn nordic_poles(&mut self, z: f64) -> String {
        let roof = self.mat("Roof");
        let (out, bay) = (self.half[0] + self.thick, self.bay);
        let width = (0.02 * self.size[0]).clamp(0.16, 0.7);
        let n = (2. * out / width).round() as usize;
        let step = 2. * out / n as f64;
        let group = n.div_ceil(80);
        let mut s = String::new();
        for i in (0..n).step_by(group) {
            let lift = 0.1 * step * self.rng.unit();
            let mut rings = vec![];
            let end = (i + group).min(n);
            for k in i..end {
                // Only the outer edges of a group lap over its neighbours.
                let from = if k == i { -0.01 } else { 0.004 };
                let to = if k + 1 == end { 1.01 } else { 0.996 };
                for u in [from, 0.1, 0.3, 0.7, 0.9, to] {
                    let x = (k as f64 + u) * step - out;
                    let v = 2. * u - 1.;
                    let z = z + lift - 0.4 * step * (1_f64 - v * v).max(0.).sqrt() + 0.3 * step;
                    rings.push(vec![
                        [x, 0., z],
                        [x, bay, z],
                        [x, bay, self.top + 0.5 * step + 0.15],
                        [x, 0., self.top + 0.5 * step + 0.15],
                    ]);
                }
            }
            s += &loft(&roof, &rings);
        }
        s
    }
    /// Walls without a roof end in a row of pointed stakes.
    fn nordic_stakes(&mut self, stave: f64) {
        let [wall, post] = ["Wall", "Post"].map(|r| self.mat(r));
        let (h, t) = (self.size[2], self.thick);
        // The ledge laps over the corners, so no faces share a plane there.
        for (part, l, lap) in [("Coping", self.bay, 0.), ("Ledge", self.end_length(), 0.01)] {
            let n = (l / (1.3 * stave)).round().clamp(1., 100.) as usize;
            let step = l / n as f64;
            let mut s = block(
                &post,
                [-lap, -0.06, h - 0.02],
                [l + lap, t + 0.06, h + 0.25 * stave],
            );
            for i in 0..n {
                let x = (i as f64 + 0.5) * step;
                let tall = stave * (2.4 + 0.5 * self.rng.unit());
                let ring = |z: f64, k: f64| {
                    let a = 0.47 * step * k;
                    let b = (0.4 * t).min(0.6 * step) * k;
                    vec![
                        [x - a, 0.5 * t - 0.4 * b, z],
                        [x - 0.4 * a, 0.5 * t - b, z],
                        [x + 0.4 * a, 0.5 * t - b, z],
                        [x + a, 0.5 * t - 0.4 * b, z],
                        [x + a, 0.5 * t + b, z],
                        [x - a, 0.5 * t + b, z],
                    ]
                };
                s += &loft(
                    &wall,
                    &[ring(h, 1.), ring(h + 0.72 * tall, 1.), ring(h + tall, 0.12)],
                );
            }
            self.model(part, false, &s);
        }
        self.sides("Coping");
        self.end("Ledge", true);
        self.end("Ledge", false);
    }
    /// End walls up to the gable, one with a carved portal.
    fn nordic_ends(&mut self, relief: f64, stave: f64, foot: f64, band: f64, p: f64, slope: f64) {
        let [width, _, height] = self.size;
        let [wall, post, carve] = ["Wall", "Post", "Carve"].map(|r| self.mat(r));
        let t = self.thick;
        let fine = self.q != Quality::Blockout;
        let l = self.end_length();
        // Pieces inside the room end in the staves of the side walls.
        let inner = [t - 0.5 * relief, l - t + 0.5 * relief];
        // Below a vault they end inside its planks.
        let high = self.ends_top() + if self.roof == "vault" { 0.1 } else { 0. };
        let free = high.min(height);
        let gable = self.roof == "pitched";
        // The upper edge of the wall below a gable or a level roof.
        let edge = move |x: f64| {
            if gable {
                high + slope * (0.5 * l - (x - 0.5 * l).abs())
            } else {
                high
            }
        };
        let mut gate = self.door(0.18, 1.3, 5., 1.75);
        gate.half = gate.half.min(0.34 * width);
        self.gate.set(Some(gate));
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let mut body = self.wall(&wall, l, high, [relief, t], o, 0.);
            let rim = (0.34 * gate.half)
                .clamp(0.14, 0.7)
                .min(0.36 * (0.5 * width - gate.half));
            let mut s = String::new();
            if fine {
                let cut = o.map(|h| (h, 0.5 * rim));
                let mats = [&*wall, &*wall, &*wall, &*post];
                let z = |x: f64| [0.5 * foot, edge(x) - 0.01];
                s += &self.nordic_staves(&mats, inner, &z, cut, stave, relief);
                let spans = match o {
                    Some(o) => vec![
                        [inner[0], o.mid - o.half - 0.9 * rim],
                        [o.mid + o.half + 0.9 * rim, inner[1]],
                    ],
                    None => vec![inner],
                };
                for x in spans {
                    body += &log(&post, x, [0., foot], 0.7 * p);
                }
                if o.is_none_or(|o| o.top() + 1.1 * rim < free - band) {
                    s += &self.nordic_plate(inner, [free - band, free], 0.55 * p);
                }
                // Round posts in the corners and evenly between them.
                let n = (width / (1.15 * self.bay)).round().clamp(2., 8.) as usize | 1;
                for i in 0..=n {
                    let x = t + width * i as f64 / n as f64;
                    if o.is_none_or(|o| (x - o.mid).abs() > o.half + rim + 1.1 * p) {
                        let r = 0.8 * p;
                        let line = [[0.02, 0.], [r, 0.], [0.94 * r, 1.], [0.02, 1.]]
                            .map(|[r, f]| [r, f * (edge(x) - 0.05)]);
                        s += &lathe(&post, [x, 0., 0.], &line, self.q.pick(8, 14, 24));
                        // Its core is solid.
                        let a = 0.62 * r;
                        let up = if self.housed() { high } else { edge(x) - 0.06 };
                        body += &block(&post, [x - a, -a, 0.], [x + a, a, up]);
                    }
                }
                // A closed end carries a weaving between shields.
                if !open {
                    let span = width / n as f64;
                    let z = free - 1.6 * band;
                    // It hangs above the high seat.
                    let tall = match self.nordic_dais() {
                        Some([_, _, k, tall]) => z - (0.18 + tall + 0.9 * k + 0.12 * free),
                        None => 0.44 * free,
                    }
                    .min(0.44 * free);
                    let wide = (0.7 * (span - 2. * p)).min(1.1 * tall);
                    if wide > 0.5 {
                        s += &self.nordic_weaving([0.5 * l, -0.35 * p, z], wide, tall, 0);
                    }
                    let r = (0.066 * free).min(0.2 * (span - 2. * p));
                    if r > 0.16 {
                        for x in [-span, span] {
                            s += &self.nordic_shields([0.5 * l + x, 0.36 * free], r, 3, 0);
                        }
                    }
                }
            }
            if let Some(o) = o {
                // The core of the jambs is solid, the frame bends around the way.
                for side in [-1., 1.] {
                    let x = [o.half + 0.02, o.half + rim - 0.04].map(|x| o.mid + side * x);
                    body += &block(
                        &post,
                        [x[0].min(x[1]), -0.75 * p - 0.01, 0.],
                        [x[0].max(x[1]), relief + 0.02, o.spring - 0.01],
                    );
                }
                s += &self.nordic_portal(o, rim, p, edge(0.5 * l - o.half).min(free - band));
            }
            if gable && fine && !self.housed() {
                // Crossed boards with heads on the outer face of the gable.
                let k = (0.014 * width).clamp(0.05, 0.36);
                for side in [-1., 1.] {
                    let a = 0.5 * l + 0.04 * width;
                    let line = [
                        [0., edge(0.) - slope * 0.04 * width, 1.6 * k, 0.5 * k],
                        [
                            a + 1.6 * k,
                            edge(0.5 * l) + slope * 1.6 * k,
                            1.6 * k,
                            0.5 * k,
                        ],
                    ];
                    let y = t + 0.5 * self.nordic_eave() - 0.16 * k + side * 0.4 * k;
                    let x = 0.5 * l + side * a;
                    s += &timber(&carve, [x, y, 0.], [-side, 0.], &line, 0.);
                    let at = [x - side * line[1][0], y, line[1][1]];
                    s += &self.nordic_head(at, [-side, 0.], 5. * k);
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
    /// Broad jambs with ribbons, and crossed boards above the door. Without
    /// free wall above it only the edges are carved.
    fn nordic_portal(&self, o: Hole, rim: f64, p: f64, free: f64) -> String {
        let [post, carve] = ["Post", "Carve"].map(|r| self.mat(r));
        let t = self.thick;
        let front = -0.75 * p - 0.03;
        let mut s = self.frame(&post, o, -0.01, rim, [front, t + 0.06]);
        if self.q == Quality::Blockout {
            return s;
        }
        for (inner, w) in [(-0.025, 0.14), (0.9, 0.16)] {
            s += &self.frame(
                &carve,
                o,
                inner * rim - 0.012,
                w * rim,
                [front - 0.05 * rim - 0.01, t + 0.08],
            );
        }
        if free <= 0. {
            return s;
        }
        // One run of ribbons up each side to the peak, so that they do not break
        // where the arch begins. A level lintel has its own.
        let off = 0.5 * rim;
        let arch = o.curve(24, off);
        let a = o.half + off;
        let mut runs = if o.rise > 0. {
            let mid = arch.len() / 2;
            let rest = arch[mid..].iter().rev().copied().collect();
            vec![arch[..=mid].to_vec(), rest]
        } else {
            [-a, a].map(|x| vec![[o.mid + x, o.spring]]).to_vec()
        };
        for run in &mut runs {
            run.insert(0, [run[0][0], 0.05]);
        }
        if o.rise <= 0. {
            runs.push(arch);
        }
        for run in runs {
            let (length, at) = along(run);
            if length < 1.5 * rim {
                continue;
            }
            let strands = if self.housed() { 2 } else { 3 };
            let b = self.nordic_braid_for(0.27 * rim, length, strands);
            s += &braid(&carve, &b, length, false, &|x, v, out| {
                let [x, z] = at(x.clamp(0., length), v);
                [x, front - out, z]
            });
        }
        // The hood: two boards that cross and end in heads.
        let (k, size) = (0.32 * rim, 1.2 * rim);
        let a = o.half + 1.1 * rim;
        let z = o.top() + 0.6 * rim;
        let up = z + 1.2 * rim + 0.4 * a;
        if up + 2.1 * size < free {
            for side in [-1., 1.] {
                let end = 0.42 * a;
                let line = bow(
                    [[0., z], [0.75 * a, up], [a + end, up]],
                    self.q.pick(4, 8, 14),
                    0.,
                    [1.2 * k, 0.8 * k],
                );
                // Joined where they cross, with their backs in the staves.
                let y = -0.5 * k + side * 0.1 * k;
                s += &timber(&carve, [o.mid - side * a, y, 0.], [side, 0.], &line, 0.5);
                s += &self.nordic_head([o.mid + side * end, y, up], [side, 0.], size);
            }
        }
        s
    }
    /// Groups of shields and weavings that alternate along the hall. Opposite
    /// walls begin with different ones.
    fn nordic_wall_pieces(&mut self, p: f64, [low, high]: [f64; 2]) {
        let (bay, h) = (self.bay, self.size[2]);
        let clear = bay - 2.6 * p;
        let room = high - low;
        let r = (0.06 * h)
            .clamp(0.3, 1.1)
            .min(0.44 * room)
            .min(0.44 * clear);
        if r < 0.16 {
            return;
        }
        let mid = 0.5 * bay;
        // Two and one above them, or a row where the wall is low.
        let (n, up) = if clear >= 4.3 * r && room >= 4.6 * r {
            (3, 1.1 * r + (0.3 * (room - 4. * r)).min(1.5 * r))
        } else {
            let n = (clear / (2.3 * r)).floor().clamp(1., 2.) as usize;
            (n, r + (0.4 * (room - 2. * r)).min(2. * r))
        };
        let tall = (0.84 * room).min(2. * clear);
        let wide = (0.62 * clear).min(0.8 * tall);
        let weave = tall >= 0.9 && clear >= 0.7;
        let order = if weave {
            [
                ("Shield", 0),
                ("Weaving", 1),
                ("Shield2", 1),
                ("Weaving2", 2),
            ]
        } else {
            [("Shield", 0), ("Shield2", 1), ("Shield", 0), ("Shield2", 1)]
        };
        // As many different ones as a hall has models left beside its lamp.
        let spare = 19_usize.saturating_sub(self.models.len()).clamp(2, 4);
        let order = [0, 1, 2, 3].map(|i| order[if i < spare { i } else { i - 2 }]);
        let mut done = vec![];
        for (part, kind) in order.into_iter().take(self.bays) {
            if done.contains(&part) {
                continue;
            }
            done.push(part);
            if part.starts_with("Shield") {
                let s = self.nordic_shields([mid, low + up], r, n, kind);
                self.nordic_solid(part, n, &s);
            } else {
                let z = (high - 0.05 * room).min(low + 0.4 + 1.1 * tall);
                let s = self.nordic_weaving([mid, -0.35 * p, z], wide, tall, kind);
                self.model(part, false, &s);
            }
        }
        let [x, y] = self.half;
        for i in 0..self.bays.min(4) {
            let n = (self.bays - i).div_ceil(4);
            let (a, b) = (i as f64 * bay, 4. * bay);
            let other = if self.bays < 4 { i } else { (i + 2) % 4 };
            self.text += &self.site.row(order[i].0, n, x, y - a, -b, -90.);
            self.text += &self.site.row(order[other].0, n, -x, y - a - bay, -b, 90.);
        }
    }
    /// One or two shields of a group side by side, or all three.
    fn nordic_shields(&self, [x, z]: [f64; 2], r: f64, n: usize, group: usize) -> String {
        let mut s = String::new();
        for (i, ([u, v, k], paint)) in SHIELDS[group].into_iter().take(n).enumerate() {
            let [u, v, k, paint] = match n {
                1 => [0., 0., 1., 3. * group as f64],
                2 => [2.2 * i as f64 - 1.1, 0., 1., (i + 3 * group) as f64],
                _ => [u, v, k, paint as f64],
            };
            // Its back touches the staves.
            let at = [x + u * r, -0.02 * r, z + v * r];
            s += &self.nordic_shield(at, k * r, paint as usize);
        }
        s
    }
    /// A round shield of painted boards with an iron boss, facing -Y.
    fn nordic_shield(&self, c: [f64; 3], r: f64, kind: usize) -> String {
        let [red, blue, iron, carve] = ["Red", "Blue", "Iron", "Carve"].map(|r| self.mat(r));
        let n = if self.housed() {
            self.few(12)
        } else {
            self.q.pick(8, 16, 32)
        };
        // A slice between two radii, following the curve of the shield.
        let slice = |mat: &str, k: [f64; 2], a: [f64; 2], out: f64| {
            let whole = a[1] - a[0] >= TAU - 1e-9;
            let n = ((a[1] - a[0]) / TAU * n as f64).round().max(2.) as usize;
            let front = |k: f64| c[1] - 0.14 * r * (1. - k * k) - out * r;
            let rings: Vec<_> = (0..n + usize::from(!whole))
                .map(|i| {
                    let (sin, cos) = libm::sincos(a[0] + (a[1] - a[0]) * i as f64 / n as f64);
                    let mid = 0.5 * (k[0] + k[1]);
                    [
                        [k[0], front(k[0])],
                        [mid, front(mid)],
                        [k[1], front(k[1])],
                        [k[1], c[1] + 0.06 * r],
                        [k[0], c[1] + 0.06 * r],
                    ]
                    .map(|[k, y]| [c[0] + k * r * cos, y, c[2] + k * r * sin])
                    .to_vec()
                })
                .collect();
            if whole {
                loft(mat, &rings).replace('\n', " caps=closed\n")
            } else {
                loft(mat, &rings)
            }
        };
        // Quarters, or a plain field with one ring.
        let mut s = String::new();
        let paint = match kind {
            0 => [&blue, &carve],
            1 => [&red, &carve],
            2 => [&red, &blue],
            3 => [&blue, &carve],
            _ => [&carve, &red],
        };
        if kind % 2 == 1 {
            for i in 0..4 {
                let a = FRAC_PI_2 * i as f64;
                s += &slice(paint[i % 2], [0.12, 0.97], [a, a + FRAC_PI_2], 0.);
            }
        } else {
            s += &slice(paint[0], [0.12, 0.97], [0., TAU], 0.);
            s += &slice(paint[1], [0.54, 0.7], [0., TAU], 0.014);
        }
        s += &slice(&carve, [0.92, 1.03], [0., TAU], 0.035);
        s += &slice(&iron, [0.12, 0.3], [0., TAU], 0.015);
        s + &format!(
            "  orb {iron} {} {} sides={}\n",
            show([c[0], c[1] - 0.14 * r, c[2]]),
            show([0.2 * r, 0.15 * r, 0.2 * r]),
            self.q.pick(8, 12, 20)
        )
    }
    /// Cloth in woven bands with zigzag borders, hanging from a pole at `at`.
    fn nordic_weaving(&self, at: [f64; 3], wide: f64, tall: f64, pattern: usize) -> String {
        let carve = self.mat("Carve");
        let [x, y, z] = at;
        let (teeth, bands) = WEAVINGS[pattern];
        // Fine enough for the folds, however few teeth there are.
        let k = 8_usize.div_ceil(teeth)
            * if self.housed() {
                1
            } else {
                self.q.pick(1, 1, 3)
            };
        let steps = 2 * teeth * k;
        let thin = (0.005 * tall).max(0.012);
        let edge = |i: usize, (f, tooth): (f64, f64)| {
            let u = (i % (2 * k)) as f64 / k as f64;
            let zig = if u > 1. { 2. - u } else { u };
            z - tall * f - tooth * (zig - 0.5) * 0.03 * tall
        };
        let mut s = String::new();
        let mut above = (0., 0.);
        for &(role, f, tooth) in bands {
            let rings: Vec<_> = (0..=steps)
                .map(|i| {
                    let u = i as f64 / steps as f64;
                    let at = x + wide * (u - 0.5);
                    let [a, b] = [edge(i, above), edge(i, (f, tooth))];
                    let fold = |level: f64| {
                        let k = 0.01 * wide + 0.016 * (z - level);
                        y - k * libm::sincos(TAU * 2.5 * u).0
                    };
                    vec![
                        [at, fold(a), a],
                        [at, fold(b), b],
                        [at, fold(b) + thin, b],
                        [at, fold(a) + thin, a],
                    ]
                })
                .collect();
            s += &loft(&self.mat(role), &rings);
            above = (f, tooth);
        }
        let r = 0.022 * wide + 0.008;
        s += &format!(
            "  tube {carve} {},{r} {},{r} steps=1 sides={}\n",
            show([x - 0.6 * wide, y, z]),
            show([x + 0.6 * wide, y, z]),
            self.q.pick(5, 7, 12),
            r = neat(r)
        );
        for side in [-0.56, 0.56] {
            let x = x + side * wide;
            s += &block(&carve, [x - r, y, z - r], [x + r, 0.06, z + r]);
        }
        s
    }
    /// Embers and charred logs between low stones.
    fn nordic_hearth(&mut self, half: f64) -> String {
        let [stone, post, ember] = ["Stone", "Post", "Ember"].map(|r| self.mat(r));
        let bay = self.bay;
        // In a house people pass between two fires.
        let end = (0.14 * bay).max(if self.housed() {
            (0.3 * bay).min(0.46)
        } else {
            0.
        });
        let y = [end, bay - end];
        let mut s = String::new();
        let edge = (0.34 * half).min(0.26);
        let mut kerb = |x: [f64; 2], y: [f64; 2]| {
            let z = self.rng.between(0.075, 0.115);
            let c = 0.02;
            let ring = |z: f64, c: f64| {
                vec![
                    [x[0] + c, y[0] + c, z],
                    [x[1] - c, y[0] + c, z],
                    [x[1] - c, y[1] - c, z],
                    [x[0] + c, y[1] - c, z],
                ]
            };
            s += &loft(
                &stone,
                &[ring(-0.02, 0.004), ring(z - c, 0.004), ring(z, c)],
            );
        };
        let n = ((y[1] - y[0]) / (1.9 * edge)).round().clamp(2., 14.) as usize;
        for i in 0..n {
            let at = [i, i + 1].map(|k| y[0] + (y[1] - y[0]) * k as f64 / n as f64);
            kerb([-half, edge - half], at);
            kerb([half - edge, half], at);
        }
        for i in 0..3 {
            let x = [i, i + 1].map(|k| (half - edge) * (2. * k as f64 / 3. - 1.));
            kerb(x, [y[0], y[0] + edge]);
            kerb(x, [y[1] - edge, y[1]]);
        }
        let inner = half - edge;
        s += &block(
            &post,
            [-inner, y[0] + edge, -0.02],
            [inner, y[1] - edge, 0.03],
        );
        let length = y[1] - y[0] - 2. * edge;
        for i in 0..self.q.pick(0, 80, 130) {
            let r = self.rng.between(0.03, 0.075) * (inner / 0.4).clamp(0.8, 1.8);
            let at = [
                (inner - r) * self.rng.between(-1., 1.),
                y[0] + edge + length * self.rng.between(0.06, 0.94),
                0.035,
            ];
            let mat = if i % 5 < 2 { &post } else { &ember };
            s += &format!(
                "  ico {mat} {} {} level=1\n",
                show(at),
                show([r, 0.7 * r, 0.6 * r])
            );
        }
        for i in 0..self.q.pick(0, 4, 6) {
            let r = 0.05 * (inner / 0.4).clamp(0.8, 1.8);
            let c = y[0] + edge + length * (i as f64 + 0.5) / self.q.pick(1, 4, 6) as f64;
            let [a, b] = [
                self.rng.between(-0.3, 0.3) * length * 0.3,
                self.rng.between(0.6, 0.9) * inner,
            ];
            s += &format!(
                "  tube {post} {},{r} {},{r} steps=1 sides=7\n",
                show([-b, c - a, 0.06 + 0.4 * r]),
                show([b, c + a, 0.08 + 0.8 * r]),
                r = neat(r)
            );
        }
        s
    }
    /// Depth of the platform at a closed end, how far its lower step reaches
    /// out, and the size of the seat on it.
    fn nordic_dais(&self) -> Option<[f64; 4]> {
        let [width, depth, height] = self.size;
        let deep = (0.1 * depth).clamp(1.1, 7.);
        let k = (0.06 * width).clamp(0.36, 1.7).min(0.17 * height);
        // A narrower step would stop people on their way up.
        let tread = (0.12 * deep).clamp(0.26, 0.4);
        (self.doors < 2 && width >= 5. && depth >= 8.)
            .then(|| [deep, tread, k, (0.42 * height).min(4.4 * k)])
    }
    /// A high seat between carved posts on two low steps at the far end.
    fn nordic_seat(&mut self, [deep, tread, k, tall]: [f64; 4]) {
        let [post, plank, carve] = ["Post", "Plank", "Carve"].map(|r| self.mat(r));
        let wide = 0.19 * self.size[0];
        let back = self.half[1];
        let mut s = String::new();
        for (i, k) in [tread, 0.].into_iter().enumerate() {
            let z = 0.09 * i as f64;
            s += &block(
                &plank,
                [-wide - k, back - deep - k, z - 0.01],
                [wide + k, back - 0.02, z + 0.09],
            );
            s += &block(
                &carve,
                [-wide - k - 0.015, back - deep - k - 0.015, z + 0.045],
                [wide + k + 0.015, back - deep - k + 0.05, z + 0.082],
            );
        }
        let y = back - (0.3 * deep).min(0.7 * k);
        let z = 0.18;
        let sit = (0.62 * k).min(0.5);
        // The seat with its arms, then a high back.
        s += &block(&post, [-k, y - 0.9 * k, z - 0.01], [k, y, z + sit]);
        s += &block(
            &carve,
            [-1.02 * k, y - 0.95 * k, z + sit - 0.01],
            [1.02 * k, y, z + sit + 0.07 * k],
        );
        let high = 0.74 * tall;
        s += &block(&post, [-k, y - 0.06 * k, z], [k, y + 0.08 * k, z + high]);
        for x in [-1., 1.] {
            s += &self.nordic_pole([x * k, y, z], 0.16 * k, tall, tall, [0., TAU]);
            let at = [x * k, y - 0.05 * k, z + tall + 0.12 * k];
            s += &self.nordic_head(at, [0., -1.], 0.42 * k);
            s += &block(
                &carve,
                [x * k - 0.09 * k, y - 0.95 * k, z + sit + 0.46 * k],
                [x * k + 0.09 * k, y, z + sit + 0.58 * k],
            );
            s += &block(
                &post,
                [x * k - 0.07 * k, y - 0.9 * k, z],
                [x * k + 0.07 * k, y - 0.76 * k, z + sit + 0.48 * k],
            );
        }
        if self.q != Quality::Blockout {
            // Ribbons across the back below a light rail.
            let b = self.nordic_braid_for(0.15 * k, 1.7 * k, 3);
            let low = z + sit + 0.4 * k;
            let n = ((z + high - low) / (0.62 * k)).floor().clamp(1., 6.) as usize;
            for i in 0..n {
                let z = low + (i as f64 + 0.5) * (z + high - low) / n as f64;
                s += &braid(&carve, &b, 1.7 * k, false, &|x, v, out| {
                    [x - 0.85 * k, y - 0.06 * k - out, z + v]
                });
            }
        }
        s += &block(
            &carve,
            [-1.02 * k, y - 0.11 * k, z + high - 0.05 * k],
            [1.02 * k, y + 0.12 * k, z + high + 0.06 * k],
        );
        for x in [-0.8, 0.8] {
            let at = [x * wide, y - 0.3 * deep, z - 0.01];
            s += &self.nordic_fire(at, 0.42 * k, 1.25 * k);
        }
        // One box for each part, or both steps would join to a single high one.
        self.model("Dais", true, &s);
        self.text += &self.site.put("Dais", 0., 0., 0.);
    }
    /// An iron bowl of embers on a stem.
    fn nordic_fire(&self, at: [f64; 3], r: f64, stem: f64) -> String {
        let [iron, ember] = ["Iron", "Ember"].map(|r| self.mat(r));
        let z = stem - 0.5 * r;
        let line = [
            [0.02 * r, 0.],
            [0.62 * r, 0.],
            [0.5 * r, 0.12 * r],
            [0.1 * r, 0.2 * r],
            [0.1 * r, z],
            [0.6 * r, z + 0.18 * r],
            [r, z + 0.6 * r],
            [1.06 * r, z + 0.74 * r],
            [0.96 * r, z + 0.74 * r],
            [0.5 * r, z + 0.4 * r],
            [0.02 * r, z + 0.3 * r],
        ];
        let sides = if self.housed() {
            10
        } else {
            self.q.pick(8, 16, 28)
        };
        lathe(&iron, at, &line, sides)
            + &format!(
                "  orb {ember} {} {} sides=12\n",
                show([at[0], at[1], at[2] + z + 0.56 * r]),
                show([0.78 * r, 0.78 * r, 0.22 * r])
            )
    }
    /// An iron ring with carved ribbons and fire bowls, on three chains.
    fn nordic_wheel(&self) -> String {
        let [carve, iron] = ["Carve", "Iron"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        let r = (0.055 * width).min(0.12 * h).clamp(0.2, 1.9);
        // Well above the light, so that the ribbons do not turn white.
        let z = self.lamp() + 0.05 * h;
        let sides = if self.housed() {
            20
        } else {
            self.q.pick(12, 24, 48)
        };
        let (tall, inner) = (0.2 * r, 0.9 * r);
        let line = [[inner, 0.], [r, 0.], [r, tall], [inner, tall]];
        let mut s = lathe(&iron, [0., 0., z], &line, sides);
        let up = z + 1.7 * r;
        if self.q != Quality::Blockout {
            let b = self.nordic_braid_for(0.27 * tall, TAU * r, 2);
            s += &braid(&carve, &b, TAU * r, true, &|x, v, out| {
                let (sin, cos) = libm::sincos(x / r);
                [(r + out) * cos, (r + out) * sin, z + 0.5 * tall + v]
            });
            let k = 0.15 * r;
            for i in 0..6 {
                let (b, a) = libm::sincos(TAU * (i as f64 + 0.5) / 6.);
                let at = [0.95 * r * a, 0.95 * r * b, z + tall - 0.02 * r];
                s += &self.nordic_fire(at, k, 0.9 * k);
            }
        }
        for i in 0..3 {
            let (b, a) = libm::sincos(TAU * i as f64 / 3.);
            s += &beam(
                &iron,
                [0.95 * r * a, 0.95 * r * b, z + 0.9 * tall],
                [0., 0., up],
                0.035 * r,
                0.035 * r,
            );
        }
        s += &format!(
            "  hoop {iron} {} {} {} sides=12\n",
            show([0., 0., up - 0.12 * r]),
            neat(0.09 * r),
            neat(0.025 * r)
        );
        s + &beam(
            &iron,
            [0., 0., up - 0.03],
            [0., 0., self.ceiling + 0.02],
            0.05 * r,
            0.05 * r,
        )
    }
}
