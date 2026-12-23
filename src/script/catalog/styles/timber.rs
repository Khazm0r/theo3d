//! Boards between posts, curved braces, a plank floor and an open pitched
//! roof on king post trusses. The wood stands on a low stone sill.
use super::openings::Hooks;
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "timber",
    prefix: "ThTimber",
    arch: "flat",
    roof: "pitched",
    windows: "tall",
    bay: 0.26,
    columns: 11.,
    thick: [0.02, 0.24, 0.6],
    lamp: ("ffdfba", 1.2),
    materials: r#"mat ThTimberWall 97704c detail=wood age=.3 smooth=30
mat ThTimberBoard 846043 detail=wood age=.3 smooth=30 seed=7
mat ThTimberFloor 8f7253 detail=wood age=.3 smooth=30
mat ThTimberPlank 7f6245 detail=wood age=.3 smooth=30 seed=5
mat ThTimberPost 5a3f29 detail=wood age=.3 smooth=30
mat ThTimberBeam 5a3f29 detail=wood age=.3 smooth=30 seed=3
mat ThTimberStone 8a8375 detail=hewn dirt=.4 smooth=20
mat ThTimberIron 2c2a28 detail=metal metal=.7 rough=.55 rust=.3
mat ThTimberLight ffc466 glow=5,2.3,.5 rough=.4
mat ThTimberPlaster dccfb2 detail=plaster age=.3 smooth=20
mat ThTimberShingle 6b5a49 detail=wood edges=.3 rough=.9 smooth=20
mat ThTimberSlate 57483b detail=wood edges=.3 rough=.9 smooth=20 seed=3
mat ThTimberPaint 4b6650 detail=wood contrast=.3 age=.5 rough=.7 smooth=20
mat ThTimberBrick 8a4a35 958876 texture=brick texels=512 detail=stone frequency=2 contrast=.3 bump=.06 rough=.9
mat ThTimberPane 2b3336 rough=.12"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.timber_doorway(s)),
        facade: Some(|k, s| k.timber_facade(s)),
        corner: Some(|k, s| k.timber_corner(s)),
        eaves: Some(|k, s| k.timber_eaves(s)),
        gable: Some(|k, s| k.timber_gable(s)),
        roof: Some(|k, s| k.timber_roof(s)),
        steps: Some(|k, size, n| k.timber_steps(size, n)),
        rail: Some(|k, long| k.timber_banister(long)),
        ..Hooks::NONE
    },
};

/// An upright post with chamfered corners.
fn post(mat: &str, x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> String {
    let c = 0.16 * (x[1] - x[0]).min(y[1] - y[0]);
    let ring = |z: f64, c: f64| {
        vec![
            [x[0] + c, y[0], z],
            [x[1] - c, y[0], z],
            [x[1], y[0] + c, z],
            [x[1], y[1] - c, z],
            [x[1] - c, y[1], z],
            [x[0] + c, y[1], z],
            [x[0], y[1] - c, z],
            [x[0], y[0] + c, z],
        ]
    };
    let e = 1.5 * c;
    let tiny = 0.02 * c;
    if z[1] - z[0] < 8. * e {
        return loft(mat, &[ring(z[0], c), ring(z[1], c)]);
    }
    loft(
        mat,
        &[
            ring(z[0], tiny),
            ring(z[0] + e, tiny),
            ring(z[0] + 2. * e, c),
            ring(z[1] - 2. * e, c),
            ring(z[1] - e, tiny),
            ring(z[1], tiny),
        ],
    )
}

impl Kit<'_> {
    pub(super) fn timber(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t, half) = (self.bay, self.thick, self.half);
        let [wall, board, floor, plank, oak, beam_mat, stone, iron] = [
            "Wall", "Board", "Floor", "Plank", "Post", "Beam", "Stone", "Iron",
        ]
        .map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let depth = (0.022 * width).clamp(0.14, 0.55).min(0.08 * height);
        let mut rise = 0.;
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = height + depth;
            }
            "pitched" => {
                // The roof of a building has eaves of its own.
                let hang = self.overhang;
                if self.housed() {
                    self.overhang = 0.;
                }
                rise = self.pitched(&board, &beam_mat, &wall, depth);
                self.overhang = hang;
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);

        // Lying boards behind a frame of posts, rails and braces.
        let relief = if fine { 0.025 } else { 0. };
        let foot = (0.07 * height).clamp(0.2, 0.7);
        let cladding = Courses {
            height: (0.034 * height).clamp(0.19, 0.6),
            length: 1e9,
            relief,
            bevel: 0.016,
            rough: 0.35,
        };
        let hole = self.window(0.46 * bay, 0.24, 0.76);
        let body = self.wall(&board, bay, top, [relief, t], hole, 0.);
        self.model("Bay", true, &body);
        self.sides("Bay");
        let p = (0.075 * bay).min(0.045 * width).clamp(0.1, 0.42);
        let rim = 0.55 * p;
        if fine {
            let mats = [&*wall, &*wall, &*board];
            let cut = hole.map(|h| (h, 0.5 * rim));
            let mut s = self.courses(&mats, bay, [foot, top], cut, &cladding);
            s += &block(&stone, [0., -0.05, 0.], [bay, 0.05, foot]);
            // Rails above the sill and below the plate.
            s += &block(
                &beam_mat,
                [0., -0.45 * p, foot - 0.01],
                [bay, 0.03, foot + 0.7 * p],
            );
            if self.roof != "vault" {
                s += &block(&beam_mat, [0., -0.6 * p, free - 0.9 * p], [bay, 0.03, free]);
            }
            if let Some(o) = hole {
                s += &self.frame(&oak, o, -0.01, rim, [-0.3 * p, t + 0.03]);
                let a = o.half + 1.6 * rim;
                s += &block(
                    &beam_mat,
                    [o.mid - a, -0.5 * p, o.sill - 0.8 * rim],
                    [o.mid + a, t + 0.05, o.sill + 0.005],
                );
                let rows = ((o.top() - o.sill) / (1.1 * o.half)).round().clamp(2., 7.) as usize;
                s += &self.bars(
                    &oak,
                    o,
                    [3, rows],
                    0.3 * rim,
                    [0.4 * t, 0.4 * t + 0.3 * rim],
                );
            }
            // Curved braces between post and plate.
            if self.roof != "vault" {
                let gap = hole.map_or(0.42 * bay, |o| 0.5 * bay - o.half - rim);
                let k = (gap - 0.5 * p).min(0.3 * free);
                if k > 0.8 * p {
                    for side in [-1., 1.] {
                        let x = 0.5 * bay + side * (0.5 * bay - 0.45 * p);
                        s += &self.brace(
                            &oak,
                            [x, free - 0.8 * p],
                            -side * k,
                            1.9 * k,
                            0.55 * p,
                            [-0.42 * p, 0.03],
                        );
                    }
                }
            }
            self.model("Frame", false, &s);
            self.sides("Frame");
        }
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.4 * t + 0.1 * rim);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }
        let k = 0.5 * p;
        let mut s = post(&oak, [-k, k], [-0.8 * p, 0.05], [foot, free]);
        s += &block(&stone, [-1.35 * k, -p, 0.], [1.35 * k, 0.05, foot + 0.02]);
        self.model("Post", true, &s);
        self.posts("Post");

        // Ends, with a braced gate.
        let l = self.end_length();
        let high = self.ends_top();
        let mut gate = self.door(0.2, 1.3, 4.6, 1.35);
        gate.half = gate.half.min(0.38 * width);
        self.gate.set(Some(gate));
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let body = self.wall(&board, l, high, [relief, t], o, 0.);
            self.model(part, true, &body);
            let mut s = String::new();
            let rim = (0.14 * gate.half).clamp(0.12, 0.36);
            if fine {
                let cut = o.map(|h| (h, 0.6 * rim));
                s += &self.courses(&[&wall, &wall, &board], l, [foot, high], cut, &cladding);
                // Posts share the wall evenly and leave the gate free.
                let n = (width / (1.25 * bay)).round().clamp(2., 8.) as usize;
                for i in 1..n {
                    let x = t + width * i as f64 / n as f64;
                    if o.is_none_or(|o| (x - o.mid).abs() > o.half + rim + 1.2 * p) {
                        s += &post(&oak, [x - k, x + k], [-0.6 * p, 0.03], [foot, high]);
                    }
                }
                let sides = match o {
                    Some(o) => vec![
                        [0., o.mid - o.half - 0.5 * rim],
                        [o.mid + o.half + 0.5 * rim, l],
                    ],
                    None => vec![[0., l]],
                };
                for x in sides {
                    s += &block(&stone, [x[0], -0.05, 0.], [x[1], 0.05, foot]);
                    s += &block(
                        &beam_mat,
                        [x[0], -0.45 * p, foot - 0.01],
                        [x[1], 0.03, foot + 0.7 * p],
                    );
                }
                let z = free - 0.9 * p;
                if o.is_none_or(|o| o.top() + rim < z) && self.roof != "vault" {
                    s += &block(&beam_mat, [0., -0.5 * p, z], [l, 0.03, free]);
                }
            }
            if let Some(o) = o {
                s += &self.frame(&oak, o, -0.01, rim, [-0.7 * p, t + 0.06]);
                if o.rise == 0. && fine {
                    let (z, a) = (o.top() + rim, o.half + 1.9 * rim);
                    if z + 0.8 * rim < free {
                        s += &block(
                            &beam_mat,
                            [o.mid - a, -0.85 * p, z - 0.02],
                            [o.mid + a, 0.03, z + 0.7 * rim],
                        );
                    }
                }
            }
            self.model(faced, false, &s);
            if s.is_empty() {
                continue;
            }
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(faced, near);
            }
        }
        for (near, open) in [true, false].into_iter().zip(gates) {
            self.end(if open { "Door" } else { "End" }, near);
        }

        // Long floor boards, every second one jointed in the middle.
        self.slab(&stone);
        if fine {
            let n = (width / 0.42).round().clamp(6., 40.) as usize;
            let w = width / n as f64;
            let g = (0.012 * w).max(0.004);
            let mut s = String::new();
            for i in 0..n {
                let x = i as f64 * w - 0.5 * width;
                let mat = if self.rng.unit() < 0.5 {
                    &floor
                } else {
                    &plank
                };
                let cuts: &[[f64; 2]] = if i % 2 == 0 {
                    &[[0., 1.]]
                } else {
                    &[[0., 0.5], [0.5, 1.]]
                };
                for [a, b] in cuts {
                    s += &block(
                        mat,
                        [x + g, a * bay + g, -0.08],
                        [x + w - g, b * bay - g, 0.],
                    );
                }
            }
            self.model("Paving", false, &s);
            self.bays("Paving", 0., 0.);
        }

        let crown = self.crown(0.);
        if self.columns > 0 {
            let r = (0.026 * crown).min(0.075 * bay).clamp(0.09, 0.4);
            let lie = 2.1 * r;
            let up = crown - lie;
            let base = (1.6 * r).min(0.5);
            let mut s = post(&oak, [-r, r], [-r, r], [base, up]);
            let ring = |z: f64, w: f64| vec![[-w, -w, z], [w, -w, z], [w, w, z], [-w, w, z]];
            s += &loft(
                &stone,
                &[
                    ring(0., 1.6 * r),
                    ring(0.7 * base, 1.6 * r),
                    ring(base + 0.01, 1.2 * r),
                ],
            );
            self.model("Column", true, &s);
            let body = block(&oak, [-0.95 * r, 0., up], [0.95 * r, bay, crown]);
            self.model("Beam", true, &body);
            // Curved braces along the row, on both sides of each post.
            let k = (0.32 * bay).min(0.2 * up);
            let mut s = self.brace(
                &oak,
                [0.9 * r, up + 0.02],
                k,
                1.25 * k,
                r,
                [-0.5 * r, 0.5 * r],
            );
            s += &self.brace(
                &oak,
                [-0.9 * r, up + 0.02],
                -k,
                1.25 * k,
                r,
                [-0.5 * r, 0.5 * r],
            );
            s += &block(
                &iron,
                [-1.04 * r, -1.04 * r, base + 0.25 * r],
                [1.04 * r, 1.04 * r, base + 0.55 * r],
            );
            self.model("Brace", false, &s);
            for x in [-self.aisle, self.aisle] {
                self.lines("Column", x, 0.);
                self.lines("Brace", x, 90.);
                self.bays("Beam", x, 0.);
            }
        }

        if matches!(self.roof, "beams" | "pitched") {
            // Tie beams on braces from the walls, then the king posts.
            let b = 0.45 * depth;
            let mut s = block(
                &beam_mat,
                [-half[0] - 0.1, -b, height],
                [half[0] + 0.1, b, top],
            );
            let k = (0.1 * width).min(0.2 * height);
            for side in [-1., 1.] {
                let x = side * (half[0] - 0.7 * p);
                s += &self.brace(
                    &oak,
                    [x, height + 0.02],
                    -side * k,
                    1.3 * k,
                    1.1 * b,
                    [-0.6 * b, 0.6 * b],
                );
            }
            if self.roof == "pitched" {
                let ridge = top + rise;
                let r = (0.011 * width).clamp(0.05, 0.22);
                let line = |x: f64| ridge - rise * x.abs() / (half[0] + t) - 2. * r;
                let c = 0.75 * b;
                s += &post(&oak, [-b, b], [-0.8 * b, 0.8 * b], [top - 0.01, line(0.)]);
                for side in [-1., 1.] {
                    // Principal rafters below the common ones.
                    let end = half[0] * 0.985;
                    s += &beam(
                        &beam_mat,
                        [side * end, 0., line(end) - 0.2 * c],
                        [0., 0., line(0.) - 0.2 * c],
                        1.7 * c,
                        1.8 * c,
                    );
                    let f = if fine { &[0.3, 0.58][..] } else { &[0.5][..] };
                    for &f in f {
                        let x = side * f * half[0];
                        let foot = side * (f - 0.27).max(0.0) * half[0] + side * b;
                        s += &beam(
                            &oak,
                            [foot, 0., top - 0.02],
                            [x, 0., line(x) - 0.3 * c],
                            c,
                            c,
                        );
                    }
                }
                if fine {
                    s += &block(
                        &iron,
                        [-1.1 * b, -0.88 * b, top - 0.3 * depth],
                        [1.1 * b, 0.88 * b, top + 0.3 * depth],
                    );
                }
            }
            self.model("Truss", false, &s);
            self.lines("Truss", 0., 0.);
        }
        match self.roof {
            "beams" => {
                let out = half[0] + t;
                let n = (width / (1.6 * depth + 0.35)).round().clamp(3., 40.) as usize;
                let j = 0.22 * depth;
                let mut s = String::new();
                if fine {
                    for i in 0..n {
                        let x = width * ((i as f64 + 0.5) / n as f64 - 0.5);
                        s += &block(&oak, [x - j, 0., height + 0.4 * depth], [x + j, bay, top]);
                    }
                }
                let n = (bay / 0.32).round().clamp(2., 26.) as usize;
                s += &boards(&wall, [-out, out], [0., bay], n, top, top + 0.12);
                self.model("Roof", false, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&wall, top + 0.02, top + 0.11);
            }
            "vault" => {
                self.vault(&[&floor, &plank], &beam_mat);
                self.seam(&wall);
            }
            "flat" => self.lid(&wall),
            "open" => self.coping(&beam_mat, 0.03 * height, 0.06),
            _ => {}
        }
        let body = self.lantern(&iron);
        self.fixtures(&body);
    }

    /// A curved brace from a post at `corner` to a beam above: `wide` along X,
    /// `tall` down the post.
    fn brace(
        &self,
        mat: &str,
        corner: [f64; 2],
        wide: f64,
        tall: f64,
        size: f64,
        y: [f64; 2],
    ) -> String {
        let n = self.q.pick(3, 5, 9);
        let rings: Vec<_> = (0..=n)
            .map(|i| {
                let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64 / n as f64);
                // The outer edge follows an ellipse, the inner one lies closer
                // to the corner by the width of the timber.
                let side = wide.signum();
                let at = |k: f64| {
                    [
                        corner[0] + wide * (1. - c) - side * k * c,
                        corner[1] - tall * (1. - s) + k * s,
                    ]
                };
                let (p, q) = (at(0.), at(size));
                vec![
                    [p[0], y[0], p[1]],
                    [q[0], y[0], q[1]],
                    [q[0], y[1], q[1]],
                    [p[0], y[1], p[1]],
                ]
            })
            .collect();
        loft(mat, &rings)
    }
    /// A square iron lantern on a rod.
    fn lantern(&self, iron: &str) -> String {
        let [width, _, h] = self.size;
        let r = (0.014 * width).min(0.05 * h).clamp(0.1, 0.45);
        let z = self.lamp();
        let ring = |z: f64, w: f64| vec![[-w, -w, z], [w, -w, z], [w, w, z], [-w, w, z]];
        let mut s = block(
            iron,
            [-1.1 * r, -1.1 * r, z],
            [1.1 * r, 1.1 * r, z + 0.14 * r],
        );
        s += &loft(
            iron,
            &[
                ring(z + 2.2 * r, 1.2 * r),
                ring(z + 2.3 * r, 1.2 * r),
                ring(z + 2.9 * r, 0.2 * r),
            ],
        );
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                s += &block(
                    iron,
                    [(x * 0.95 - 0.08) * r, (y * 0.95 - 0.08) * r, z],
                    [(x * 0.95 + 0.08) * r, (y * 0.95 + 0.08) * r, z + 2.25 * r],
                );
            }
        }
        s += &cylinder(
            &self.mat("Light"),
            [0., 0., z + 0.95 * r],
            0.42 * r,
            1.65 * r,
            self.q.pick(8, 12, 20),
            "",
        );
        s + &beam(
            iron,
            [0., 0., z + 2.8 * r],
            [0., 0., self.ceiling + 0.02],
            0.12 * r,
            0.12 * r,
        )
    }
}
