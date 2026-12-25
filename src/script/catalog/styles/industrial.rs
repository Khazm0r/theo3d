//! Brick between steel stanchions, wide gridded windows, trusses with purlins,
//! a concrete floor, and services along the walls.
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "industrial",
    prefix: "ThIndustrial",
    arch: "flat",
    roof: "beams",
    windows: "tall",
    bay: 0.32,
    columns: 18.,
    thick: [0.025, 0.36, 0.8],
    lamp: ("ffe6c4", 1.2),
    materials: r#"mat ThIndustrialBrick 86402c 8d8073 texture=brick scale=.75,.75 texels=512 detail=stone frequency=1.7 contrast=.3 bump=.06 rough=.9
mat ThIndustrialConcrete 9b9a95 detail=concrete age=.6
mat ThIndustrialFloor 84837f detail=concrete frequency=4 dirt=.5 rough=.46
mat ThIndustrialSteel 486066 detail=metal age=.5 rough=.44 metal=.4 smooth=24
mat ThIndustrialFrame 30373a detail=metal age=.5 rough=.46 metal=.35
mat ThIndustrialDeck 8b9294 detail=metal age=.4 rough=.5 metal=.35 smooth=20
mat ThIndustrialPipe b9bec0 detail=metal age=.3 rough=.36 metal=.4
mat ThIndustrialPaint d6a21f detail=plain edges=.7 rust=.3 rough=.6
mat ThIndustrialLight ffe3b0 glow=6,4.4,2.6 rough=.4"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.industrial_doorway(s)),
        facade: Some(|k, s| k.industrial_facade(s)),
        corner: Some(|k, s| k.industrial_corner(s)),
        eaves: Some(|k, s| k.industrial_parapet(s)),
        gable: Some(|k, s| k.industrial_parapet(s)),
        roof: Some(|k, s| k.industrial_roof(s)),
        rail: Some(|k, l| k.industrial_rail(l)),
        side: Some(|k, d| k.industrial_side(d)),
        steps: Some(|k, s, n| k.industrial_steps(s, n)),
        materials: outside::MATERIALS,
        ..Hooks::NONE
    },
};

/// Edges on the joints: bricks are 1/3 m long, two courses 2/9 m high.
const COURSES: f64 = 2. / 9.;
fn snap(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}
/// A rolled steel section: two flanges and the web between them, upright
/// around the middle with its flanges towards -Y and +Y.
fn section(mat: &str, w: f64, d: f64, z: [f64; 2]) -> String {
    let f = 0.11 * d;
    let mut s = String::new();
    for y in [-0.5 * d, 0.5 * d - f] {
        s += &block(mat, [-0.5 * w, y, z[0]], [0.5 * w, y + f, z[1]]);
    }
    s + &block(mat, [-0.45 * f, -0.5 * d, z[0]], [0.45 * f, 0.5 * d, z[1]])
}
/// The same section lying along Y, with its flanges above each other.
fn girder(mat: &str, x: f64, w: f64, y: [f64; 2], z: [f64; 2]) -> String {
    let f = 0.13 * (z[1] - z[0]);
    let mut s = String::new();
    for z in [z[0], z[1] - f] {
        s += &block(mat, [x - 0.5 * w, y[0], z], [x + 0.5 * w, y[1], z + f]);
    }
    s + &block(mat, [x - 0.45 * f, y[0], z[0]], [x + 0.45 * f, y[1], z[1]])
}

impl Kit<'_> {
    pub(super) fn industrial(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t, half) = (self.bay, self.thick, self.half);
        let [brick, concrete, floor, steel, frame, deck, pipe, paint] = [
            "Brick", "Concrete", "Floor", "Steel", "Frame", "Deck", "Pipe", "Paint",
        ]
        .map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let hero = self.q == Quality::Hero;
        let sides = self.q.pick(8, 12, 20);
        // Trusses above the free height.
        let depth = (0.07 * width).clamp(0.3, 3.).min(0.2 * height);
        let chord = (0.012 * width).clamp(0.06, 0.3).min(0.2 * depth);
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = height + depth;
            }
            "pitched" => {
                self.pitched(&deck, &steel, &brick, chord);
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);

        let foot = snap((0.05 * height).clamp(0.2, 0.8), COURSES);
        let hole = self.window(0.68 * bay, 0.2, 0.78).map(|mut o| {
            let a = snap(0.5 * bay - o.half, 1. / 6.).max(1. / 6.);
            o.half = 0.5 * bay - a;
            o.sill = snap(o.sill, COURSES);
            o
        });
        self.light = hole;
        let body = self.wall(&brick, bay, top, [0., t], hole, 0.);
        self.model("Bay", true, &body);
        self.sides("Bay");
        let mut s = block(&concrete, [0., -0.03, 0.], [bay, 0.02, foot]);
        if self.roof != "vault" {
            s += &block(
                &concrete,
                [0., -0.03, free - 0.045 * height],
                [bay, 0.02, free],
            );
        }
        if let Some(o) = hole {
            s += &block(
                &concrete,
                [o.mid - o.half - 0.12, -0.06, o.sill - 0.12],
                [o.mid + o.half + 0.12, t + 0.05, o.sill + 0.005],
            );
            if o.rise == 0. {
                let k = (0.05 * height).clamp(0.12, 0.45);
                s += &block(
                    &concrete,
                    [0., -0.02, o.spring - 0.005],
                    [bay, t + 0.02, o.spring + k],
                );
            } else {
                s += &self.frame(&concrete, o, -0.01, 0.05 * bay, [-0.03, t + 0.02]);
            }
        }
        self.model("Trim", false, &s);
        self.sides("Trim");
        if let Some(o) = hole {
            // Small panes in larger leaves.
            let y = 0.45 * t;
            let bar = (0.012 * o.half).clamp(0.025, 0.07);
            let rim = 2.2 * bar;
            let mut s = self.frame(&frame, o, -rim, rim + 0.01, [y, y + 3. * bar]);
            let pane = (0.045 * height).clamp(0.3, 0.95);
            let most = self.q.pick([4, 5], [8, 14], [12, 20]);
            let nx = (2. * o.half / pane).round().clamp(2., most[0] as f64) as usize;
            let nz = ((o.top() - o.sill) / (1.25 * pane))
                .round()
                .clamp(2., most[1] as f64) as usize;
            s += &self.bars(&frame, o, [nx, nz], bar, [y + 0.6 * bar, y + 1.8 * bar]);
            let leaves = [(nx / 4).clamp(1, 4) + 1, (nz / 5).clamp(1, 3) + 1];
            s += &self.bars(&frame, o, leaves, 2.4 * bar, [y - 0.4 * bar, y + 2.6 * bar]);
            self.model("Grid", false, &s);
            self.sides("Grid");
            if self.glass {
                let body = self.pane(o, y + 1.1 * bar);
                self.model("Glass", false, &body);
                self.sides("Glass");
            }
        }
        // Stanchions between the bays.
        let post = (0.055 * bay)
            .clamp(0.12, 0.42)
            .max(0.012 * height)
            .min(0.045 * width);
        let mut s = String::new();
        let shift = |s: String, y: f64| -> String {
            s.lines()
                .map(|l| format!("{l} at={}\n", show([0., y, 0.])))
                .collect()
        };
        s += &shift(
            section(&steel, 0.9 * post, post, [0., free]),
            -0.5 * post + 0.01,
        );
        s += &block(
            &concrete,
            [-0.8 * post, -1.35 * post, 0.],
            [0.8 * post, 0.05, 0.5 * post],
        );
        self.model("Post", true, &s);
        self.posts("Post");

        // Ends with a wide steel portal.
        let l = self.end_length();
        let high = self.ends_top();
        let mut gate = self.door(0.26, 1.5, 7., 1.05);
        gate.half = gate.half.min(0.4 * width);
        self.gate.set(Some(gate));
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let body = self.wall(&brick, l, high, [0., t], o, 0.);
            self.model(part, true, &body);
            let mut s = String::new();
            let spans = match o {
                Some(o) => vec![[0., o.mid - o.half], [o.mid + o.half, l]],
                None => vec![[0., l]],
            };
            for x in &spans {
                s += &block(&concrete, [x[0], -0.03, 0.], [x[1], 0.02, foot]);
            }
            if let Some(o) = o {
                let rim = (0.09 * o.half).clamp(0.08, 0.3);
                s += &self.frame(&steel, o, -0.01, rim, [-0.09, t + 0.05]);
                if o.rise == 0. && fine {
                    // A sliding leaf stands open beside the gate.
                    let [w, z] = [2. * o.half, o.top()];
                    let room = 0.5 * l - o.half - t - 1.4 * post;
                    let track = z + 1.3 * rim;
                    if track + 0.2 < free {
                        let w = w.min(room);
                        let [a, b] = [o.mid + o.half + 0.5 * rim, o.mid + o.half + w];
                        s += &block(
                            &frame,
                            [o.mid - o.half, -0.2, track],
                            [b, -0.1, track + 0.5 * rim],
                        );
                        if b - a > 0.4 {
                            let n = ((b - a) / 0.35).round().clamp(2., 12.) as usize;
                            for i in 0..n {
                                let x = [i, i + 1].map(|i| a + (b - a) * i as f64 / n as f64);
                                s += &block(
                                    &deck,
                                    [x[0] + 0.012, -0.15, 0.06],
                                    [x[1] - 0.012, -0.1, track],
                                );
                            }
                            for z in [0.16, 0.5 * z, z - 0.1] {
                                s += &block(&steel, [a, -0.2, z - 0.07], [b, -0.12, z + 0.07]);
                            }
                            s += &beam(
                                &steel,
                                [a + 0.05, -0.17, 0.2],
                                [b - 0.05, -0.17, 0.5 * z],
                                0.1,
                                0.05,
                            );
                        }
                    }
                }
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                self.end(faced, near);
            }
        }

        // Cast slabs, and painted lines beside the way.
        self.slab(&concrete);
        self.paving(&floor, (width / 6.).clamp(1., 5.), 0.012, 0.006);
        let crown = self.crown(0.);
        if width >= 5. {
            let w = (0.006 * width).clamp(0.05, 0.14);
            let x = 0.2 * width;
            let z = if fine { 0.006 } else { 0.004 };
            let mut s = String::new();
            for x in [-x, x] {
                s += &block(&paint, [x - w, 0., -0.01], [x + w, bay, z]);
            }
            self.model("Lines", false, &s);
            self.bays("Lines", 0., 0.);
        }

        if self.columns > 0 {
            let w = (0.03 * crown)
                .min(0.1 * bay)
                .clamp(0.14, 0.02 * width.max(8.) + 0.1);
            let lie = (1.7 * w).min(0.12 * crown);
            let up = crown - lie;
            let mut s = section(&steel, w, 1.05 * w, [0., up]);
            s += &block(
                &concrete,
                [-0.95 * w, -0.95 * w, 0.],
                [0.95 * w, 0.95 * w, 0.32 * w],
            );
            s += &block(
                &steel,
                [-0.75 * w, -0.75 * w, 0.32 * w],
                [0.75 * w, 0.75 * w, 0.4 * w],
            );
            s += &block(
                &steel,
                [-0.62 * w, -0.75 * w, up - 0.08 * w],
                [0.62 * w, 0.75 * w, up],
            );
            s += &block(
                &paint,
                [-0.53 * w, -0.56 * w, 0.4 * w],
                [0.53 * w, 0.56 * w, 1.3_f64.min(0.3 * up)],
            );
            if fine {
                for x in [-0.6, 0.6] {
                    for y in [-0.6, 0.6] {
                        s += &cylinder(&frame, [x * w, y * w, 0.43 * w], 0.06 * w, 0.08 * w, 6, "");
                    }
                }
                // Braces along the row stiffen the girder.
                for y in [-1., 1.] {
                    let k = (0.14 * bay).min(0.2 * up);
                    s += &beam(
                        &steel,
                        [0., y * 0.4 * w, up - k],
                        [0., y * (0.4 * w + k), up + 0.02],
                        0.3 * w,
                        0.18 * w,
                    );
                }
            }
            self.model("Column", true, &s);
            let mut s = girder(&steel, 0., 0.85 * w, [0., bay], [up, crown]);
            if hero {
                for y in [0.25, 0.5, 0.75] {
                    s += &block(
                        &steel,
                        [-0.36 * w, y * bay - 0.04 * w, up + 0.02],
                        [0.36 * w, y * bay + 0.04 * w, crown - 0.02],
                    );
                }
            }
            self.model("Beam", true, &s);
            for x in [-self.aisle, self.aisle] {
                self.lines("Column", x, 0.);
                self.bays("Beam", x, 0.);
            }
        }

        match self.roof {
            "beams" => {
                // Pratt trusses, purlins on every second node, then the deck.
                let c = chord;
                let nodes = 2 * ((width / (1.15 * depth)) / 2.).round().clamp(2., 8.) as usize;
                let low = height + 0.5 * c;
                let up = top - 1.9 * c;
                let step = (width + 0.2) / nodes as f64;
                let x = |i: usize| i as f64 * step - 0.5 * width - 0.1;
                let mut s = String::new();
                for z in [low, up] {
                    for y in [-0.42 * c, 0.42 * c] {
                        s += &beam(&steel, [x(0), y, z], [x(nodes), y, z], c, 0.5 * c);
                    }
                }
                for i in 1..nodes {
                    s += &beam(&steel, [x(i), 0., low], [x(i), 0., up], 0.55 * c, 0.4 * c);
                }
                for i in 0..nodes {
                    let (a, b) = if i < nodes / 2 {
                        (i, i + 1)
                    } else {
                        (i + 1, i)
                    };
                    s += &beam(&steel, [x(a), 0., up], [x(b), 0., low], 0.5 * c, 0.4 * c);
                }
                if hero {
                    for i in 0..=nodes {
                        for z in [low, up] {
                            let [a, b] =
                                [x(i) - 1.1 * c, x(i) + 1.1 * c].map(|v| v.clamp(x(0), x(nodes)));
                            s += &block(
                                &steel,
                                [a, -0.13 * c, z - 0.8 * c],
                                [b, 0.13 * c, z + 0.8 * c],
                            );
                        }
                    }
                }
                self.model("Truss", false, &s);
                self.lines("Truss", 0., 0.);
                let mut s = String::new();
                for i in 0..=nodes {
                    let x = x(i).clamp(0.6 * c - half[0], half[0] - 0.6 * c);
                    s += &girder(&steel, x, 0.9 * c, [0., bay], [top - 1.45 * c, top]);
                }
                // Folded sheets, one part per bay.
                let out = half[0] + t;
                let n = (2. * out / (0.02 * width).clamp(0.22, 0.6)).round() as usize;
                let n = if fine { n.clamp(8, 110) } else { 4 };
                let h = (0.3 * 2. * out / n as f64).min(0.14);
                let mut line = vec![];
                for i in 0..n {
                    let p = |k: f64| 2. * out * (i as f64 + k) / n as f64 - out;
                    line.extend([[p(0.), h], [p(0.12), 0.], [p(0.5), 0.], [p(0.62), h]]);
                }
                line.push([out, h]);
                let rings: Vec<_> = line
                    .iter()
                    .map(|[x, z]| {
                        let hi = top + h + 0.08;
                        vec![
                            [*x, 0., top + z],
                            [*x, bay, top + z],
                            [*x, bay, hi],
                            [*x, 0., hi],
                        ]
                    })
                    .collect();
                s += &loft(&deck, &rings);
                self.model("Roof", false, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&concrete, top, top + h + 0.1);
            }
            "pitched" => {
                let ridge = self.ceiling;
                let c = 0.7 * chord;
                let rise = ridge - top;
                let mut s = String::new();
                for y in [-0.6 * c, 0.6 * c] {
                    s += &block(
                        &steel,
                        [-half[0] - 0.1, y - 0.3 * c, height],
                        [half[0] + 0.1, y + 0.3 * c, top],
                    );
                }
                let z = |x: f64| top + rise * (1. - x.abs() / (half[0] + t)) - 0.024 * width;
                for side in [-1., 1.] {
                    let x = |f: f64| side * f * half[0];
                    for (a, b) in [
                        (0.25, 0.25),
                        (0.5, 0.25),
                        (0.5, 0.5),
                        (0.75, 0.5),
                        (0.75, 0.75),
                    ] {
                        if z(x(a)) > top + 0.1 {
                            s += &beam(
                                &steel,
                                [x(a), 0., z(x(a))],
                                [x(b), 0., height + 0.5 * c],
                                0.8 * c,
                                0.6 * c,
                            );
                        }
                    }
                }
                s += &beam(
                    &steel,
                    [0., 0., z(0.)],
                    [0., 0., height + 0.5 * c],
                    0.8 * c,
                    0.6 * c,
                );
                self.model("Truss", false, &s);
                self.lines("Truss", 0., 0.);
            }
            "vault" => self.vault(&[&deck], &steel),
            "flat" => self.lid(&concrete),
            _ => self.coping(&concrete, 0.03 * height, 0.05),
        }

        // Pipes on one wall, a round duct below the roof on the other.
        if fine && height >= 3. && self.roof != "vault" {
            let r = (0.008 * height).clamp(0.035, 0.14);
            let y = -post - 1.6 * r;
            let mut s = String::new();
            for (i, k) in [1.5, 1., 0.7].into_iter().enumerate() {
                let z = free - 0.052 * height - 0.12 - r * (2. + 4. * i as f64);
                let mat = [&pipe, &paint, &steel][i];
                let at = |x: f64| show([x, y, z]);
                s += &format!(
                    "  tube {mat} {},{r} {},{r} steps=1 sides={sides}\n",
                    at(0.),
                    at(bay),
                    r = neat(k * r)
                );
                for x in [0.06 * bay, 0.94 * bay] {
                    s += &format!(
                        "  tube {mat} {},{q} {},{q} steps=1 sides={sides}\n",
                        at(x - 0.3 * r),
                        at(x + 0.3 * r),
                        q = neat(1.5 * k * r)
                    );
                }
            }
            for x in [0.2 * bay, 0.8 * bay] {
                let z = [
                    free - 0.052 * height - 0.12 - 13. * r,
                    free - 0.052 * height,
                ];
                s += &block(
                    &frame,
                    [x - 0.3 * r, y - 2.2 * r, z[0]],
                    [x + 0.3 * r, y - 1.5 * r, z[1]],
                );
                for z in z {
                    s += &block(
                        &frame,
                        [x - 0.3 * r, y - 2.2 * r, z - 0.6 * r],
                        [x + 0.3 * r, 0.02, z],
                    );
                }
            }
            self.model("Pipes", false, &s);
            self.text += &self
                .site
                .row("Pipes", self.bays, -half[0], -half[1], bay, 90.);

            let r = (0.03 * width).min(0.055 * height).clamp(0.1, 0.8);
            let z = free - 0.06 * height - 1.15 * r;
            let y = -post - 1.25 * r;
            let at = |x: f64| show([x, y, z]);
            let mut s = format!(
                "  tube {pipe} {},{r} {},{r} steps=1 sides={}\n",
                at(0.),
                at(bay),
                2 * sides,
                r = neat(r)
            );
            let n = self.q.pick(1, 2, 3);
            for i in 0..n {
                let x = (i as f64 + 0.5) * bay / n as f64;
                s += &format!(
                    "  tube {pipe} {},{q} {},{q} steps=1 sides={}\n",
                    at(x - 0.05 * r),
                    at(x + 0.05 * r),
                    2 * sides,
                    q = neat(1.07 * r)
                );
            }
            // It rests on brackets, so that it needs no roof above.
            let x = 0.25 * bay;
            let bar = (0.09 * r).clamp(0.015, 0.05);
            s += &block(
                &frame,
                [x - 0.02, y - 1.08 * r, z - 1.05 * r - bar],
                [x + 0.02, 0.02, z - 1.05 * r],
            );
            s += &beam(
                &frame,
                [x, 0., z - 1.7 * r],
                [x, y, z - 1.05 * r - 0.5 * bar],
                0.04,
                bar,
            );
            for side in [-1., 1.] {
                s += &block(
                    &frame,
                    [x - 0.02, y + side * 1.06 * r - 0.015, z - 1.1 * r],
                    [x + 0.02, y + side * 1.06 * r + 0.015, z + 0.05],
                );
            }
            self.model("Duct", false, &s);
            self.text += &self
                .site
                .row("Duct", self.bays, half[0], half[1], -bay, -90.);
        }
        let body = self.pendant(&frame);
        self.fixtures(&body);
    }

    /// A workshop lamp with a wide steel shade.
    fn pendant(&self, frame: &str) -> String {
        let [width, _, h] = self.size;
        let r = (0.024 * width).min(0.08 * h).clamp(0.16, 0.9);
        let z = self.lamp();
        let line = [
            [1., 0.],
            [1.02, 0.04],
            [0.72, 0.42],
            [0.3, 0.62],
            [0.26, 0.95],
            [0.12, 1.05],
            [0.03, 1.05],
            [0.03, 0.56],
            [0.28, 0.54],
            [0.68, 0.36],
            [0.97, 0.],
        ];
        lathe(
            frame,
            [0., 0., z],
            &line.map(|p| p.map(|v| v * r)),
            self.q.pick(10, 22, 36),
        ) + &format!(
            "  orb {} {} {} sides=14\n",
            self.mat("Light"),
            show([0., 0., z + 0.24 * r]),
            show([0.24 * r, 0.24 * r, 0.3 * r])
        ) + &beam(
            frame,
            [0., 0., z + r],
            [0., 0., self.ceiling + 0.02],
            0.05 * r,
            0.05 * r,
        )
    }
}
