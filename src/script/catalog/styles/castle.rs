//! Rough blocks, lancets in deep splays, round piers below pointed arches and
//! an oak ceiling. Without a roof the walls end in battlements.
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "castle",
    prefix: "ThCastle",
    arch: "pointed",
    roof: "beams",
    windows: "tall",
    bay: 0.3,
    columns: 12.,
    thick: [0.055, 0.55, 2.4],
    lamp: ("ffc48c", 1.7),
    materials: r#"mat ThCastleWall 8c8375 detail=hewn age=.5
mat ThCastleStone 7f7567 detail=hewn age=.5 bump=.5
mat ThCastleTrim a3988a detail=hewn bump=.4 edges=.4
mat ThCastleFloor 6c645a detail=hewn bump=.4 dirt=.5
mat ThCastleBeam 6b4a31 detail=wood age=.3
mat ThCastlePlank 7a563a detail=wood age=.3
mat ThCastleIron 6f6c68 detail=metal rust=.3
mat ThCastleCloth 7d1f22 detail=weave
mat ThCastleGold b98a3c detail=weave metal=.25 rough=.7
mat ThCastleAshlar a59d8c detail=hewn age=.35 cracks=0
mat ThCastleRubble 8b8272 detail=hewn age=.35 cracks=0
mat ThCastleDressed c2b8a4 detail=hewn bump=.4 edges=.3 dirt=.3
mat ThCastleSlate 4a5059 detail=blocks frequency=2.6 tint=2b2f35 age=.25 cracks=0
mat ThCastleFlame ffc466 glow=5,2.1,.42 rough=.4"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.castle_doorway(s)),
        facade: Some(|k, s| k.castle_facade(s)),
        corner: Some(|k, s| k.castle_corner(s)),
        whole: Some(|k, s| k.castle_whole(s)),
        rail: Some(|k, long| k.castle_rail(long)),
        side: Some(|k, d| k.castle_side(d)),
        ..Hooks::NONE
    },
};

impl Kit<'_> {
    pub(super) fn castle(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let [wall, stone, trim, floor, beam_mat, plank, iron, cloth, gold] = [
            "Wall", "Stone", "Trim", "Floor", "Beam", "Plank", "Iron", "Cloth", "Gold",
        ]
        .map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        // The ceiling lies on beams above the free height.
        let depth = (0.03 * width).clamp(0.16, 0.8).min(0.09 * height);
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = height + depth;
            }
            "pitched" => {
                self.pitched(&plank, &beam_mat, &wall, depth);
            }
            _ => {}
        }
        let top = self.top;

        // Lancets between rough courses. The splay gives light to the room.
        let relief = if fine {
            (0.012 * height).clamp(0.03, 0.09)
        } else {
            0.
        };
        let masonry = Courses {
            height: (0.05 * height).clamp(0.24, 0.9),
            length: 2.2 * (0.05 * height).clamp(0.24, 0.9),
            relief,
            bevel: 0.6 * relief,
            rough: 0.75,
        };
        let hole = self.window((0.17 * bay).clamp(0.3, 1.3), 0.2, 0.8);
        let over = hole.map_or(top, |h| top.min(height) - h.top());
        let splay = (0.55 * t).min(0.13 * bay).min(0.5 * over);
        let body = self.wall(&wall, bay, top, [relief, t], hole, splay);
        self.model("Bay", true, &body);
        self.sides("Bay");
        let rim = (0.05 * bay).clamp(0.07, 0.34).min(0.25 * over);
        if fine {
            let cut = hole.map(|h| (h, splay + 0.6 * rim));
            let base = (2. * masonry.height).min(0.3 * height);
            let mut s = self.courses(
                &[&wall, &wall, &wall, &stone],
                bay,
                [base, top],
                cut,
                &masonry,
            );
            // A heavier plinth without joints to the bay above.
            let foot = Courses {
                height: base,
                length: 1.4 * masonry.length,
                ..masonry
            };
            s += &self.courses(&[&stone], bay, [0., base], cut, &foot);
            if let Some(h) = hole {
                s += &self.voussoirs(&trim, h, splay, rim, [-0.5 * relief, relief + 0.05]);
                let bar = 0.05 * h.half + 0.015;
                let rows = (h.top() / (6. * h.half)).round().clamp(2., 9.) as usize;
                s += &self.bars(&iron, h, [2, rows], bar, [0.86 * t, 0.86 * t + bar]);
            }
            self.model("Stones", false, &s);
            self.sides("Stones");
        }
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.9 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }

        // Ends, with the gate in a stepped portal.
        let l = self.end_length();
        let high = self.ends_top();
        let gate = self.door(0.2, 1.4, 5.5, 1.7);
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Face", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let body = self.wall(&wall, l, high, [relief, t], o, 0.);
            self.model(part, true, &body);
            let rim = (0.12 * gate.half).clamp(0.12, 0.42);
            let mut s = String::new();
            if fine {
                let cut = o.map(|h| (h, 0.7 * rim));
                s += &self.courses(&[&wall, &wall, &wall, &stone], l, [0., high], cut, &masonry);
            }
            if open {
                s += &self.voussoirs(&trim, gate, -0.01, rim, [-relief - 0.04, t + 0.04]);
                if fine {
                    s += &self.frame(&trim, gate, 1.02 * rim, 0.3 * rim, [-relief - 0.09, 0.05]);
                }
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                if !s.is_empty() {
                    self.end(faced, near);
                }
            }
        }
        self.slab(&stone);
        self.paving(
            &format!("{floor}/{floor}/{stone}"),
            (width / 16.).clamp(0.45, 2.4),
            0.02,
            0.02,
        );

        // Shafts between the bays carry the beams on corbels.
        let shaft = (0.055 * bay).min(0.045 * width).clamp(0.1, 0.42);
        let mut s = String::new();
        if self.roof != "open" {
            let z = if self.roof == "vault" { top } else { height };
            let c = (1.2 * shaft).min(0.1 * z);
            for (i, w) in [1.6, 1.15, 0.7].into_iter().enumerate() {
                let hi = z - i as f64 * c * 0.7;
                let w = w * shaft;
                s += &block(&trim, [-w, -1.1 * w, hi - 0.7 * c], [w, 0.1, hi]);
            }
        }
        if self.model("Corbel", false, &s) {
            self.posts("Corbel");
        }

        // Round piers in drums below pointed arches.
        let crown = self.crown(0.5 * shaft);
        let r = (0.058 * crown)
            .min(0.15 * bay)
            .clamp(0.14, 0.05 * width.max(8.));
        if self.columns > 0 {
            let sides = self.q.pick(10, 20, 36);
            let arch = Hole::new(
                self.arch,
                0.5 * bay,
                bay - 1.7 * r,
                0.45 * crown,
                crown - 0.055 * crown - 0.1,
            )
            .passable();
            let head = arch.spring;
            let cap = (1.1 * r).min(0.12 * head);
            let drums = ((head - cap - 0.9 * r) / (1.5 * r)).round().clamp(1., 14.) as usize;
            let [low, up] = [0.9 * r, head - cap];
            let mut profile = vec![[0.05, 0.3 * r], [1.28 * r, 0.3 * r], [1.28 * r, 0.52 * r]];
            profile.extend([[1.12 * r, 0.68 * r], [1.12 * r, 0.8 * r], [r, low]]);
            let joint = if fine { 0.045 * r } else { 0. };
            for i in 1..drums {
                let z = low + (up - low) * i as f64 / drums as f64;
                if joint > 0. {
                    profile.extend([[r, z - joint], [r - joint, z], [r, z + joint]]);
                }
            }
            profile.extend([
                [r, up],
                [1.13 * r, up + 0.1 * cap],
                [1.13 * r, up + 0.2 * cap],
            ]);
            profile.extend([
                [1.02 * r, up + 0.26 * cap],
                [1.42 * r, up + 0.72 * cap],
                [0.05, up + 0.72 * cap],
            ]);
            let mut s = lathe(&trim, [0.; 3], &profile, sides);
            let b = 1.45 * r;
            s += &block(&stone, [-b, -b, 0.], [b, b, 0.32 * r]);
            s += &block(&trim, [-b, -b, up + 0.7 * cap], [b, b, head]);
            self.model("Column", true, &s);
            for x in [-self.aisle, self.aisle] {
                self.lines("Column", x, 0.);
            }
            let deep = 0.86 * r;
            let body = self.arcade(&wall, bay, crown, [-deep, deep], arch);
            self.model("Beam", true, &body);
            let rim = (0.4 * r).min(0.05 * bay);
            let mut parts = vec!["Beam"];
            if fine && arch.rise > 0. {
                let mut open = arch;
                // Stones stand out from the wall below on every side.
                open.spring += 0.01;
                open.sill = open.spring;
                let body = self.voussoirs(&trim, open, -0.02, rim, [-1.07 * deep, 1.07 * deep]);
                self.model("Arch", false, &body);
                parts.push("Arch");
            }
            for part in parts {
                for x in [-self.aisle, self.aisle] {
                    self.bays(part, x, 90.);
                }
            }
        }

        match self.roof {
            "beams" | "pitched" => {
                let b = 0.42 * depth;
                let half = self.half[0];
                let mut s = block(&beam_mat, [-half - 0.1, -b, height], [half + 0.1, b, top]);
                // Curved braces from the corbels.
                let reach = (0.09 * width).min(0.16 * height);
                let n = self.q.pick(3, 5, 9);
                for side in [-1., 1.] {
                    let rings: Vec<_> = (0..=n)
                        .map(|i| {
                            let (s, c) =
                                libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64 / n as f64);
                            let x = half - reach * (1. - c);
                            let z = height - reach * (1. - s);
                            let k = 0.55 * depth;
                            [[0., -b], [0., b], [k, b], [k, -b]]
                                .map(|[u, y]| [side * (x + u * c), 0.7 * y, z + u * s])
                                .to_vec()
                        })
                        .collect();
                    s += &loft(&beam_mat, &rings);
                }
                if self.roof == "pitched" {
                    let ridge = self.ceiling;
                    let post = (ridge - 0.02 * width).max(top + 0.3 * (ridge - top));
                    s += &block(&beam_mat, [-b, -b, top], [b, b, post]);
                    for side in [-1., 1.] {
                        s += &beam(
                            &beam_mat,
                            [side * b, 0., top],
                            [side * 0.45 * half, 0., top + 0.5 * (ridge - top)],
                            1.2 * b,
                            1.2 * b,
                        );
                    }
                }
                self.model("Truss", false, &s);
                self.lines("Truss", 0., 0.);
                if self.roof == "beams" {
                    let out = half + t;
                    let n = ((width / (0.5 * depth + 0.55)).round() as usize).clamp(3, 40);
                    let j = 0.2 * depth;
                    let mut s = String::new();
                    if fine {
                        for i in 0..n {
                            let x = width * ((i as f64 + 0.5) / n as f64 - 0.5);
                            let z = [height + 0.45 * depth, top];
                            s += &block(&plank, [x - j, 0., z[0]], [x + j, bay, z[1]]);
                        }
                    }
                    let n = (bay / 0.42).round().clamp(2., 22.) as usize;
                    s += &boards(&beam_mat, [-out, out], [0., bay], n, top, top + 0.25);
                    self.model("Roof", false, &s);
                    self.bays("Roof", 0., 0.);
                    self.cap(&beam_mat, top + 0.04, top + 0.24);
                }
            }
            "vault" => {
                self.vault(&[&wall], &trim);
                self.seam(&wall);
            }
            "flat" => self.lid(&wall),
            _ => self.battlements(&wall, &trim),
        }

        // Banners hang where the wall is free: on piers or between windows.
        if fine && self.bays > 1 && height >= 3. {
            let wide = (0.17 * bay).clamp(0.3, 1.5);
            let mut long = (0.32 * height).min(3.6 * wide);
            let (x, z, y) = if self.columns > 0 {
                (self.aisle, 0.93 * crown, -0.86 * r - 0.14)
            } else {
                long = long.min(0.42 * height);
                (self.half[0], 0.78 * top.min(height), -0.12)
            };
            let r = 0.022 * wide + 0.008;
            let sag = 0.02 * long;
            let y = y - 0.05 * wide;
            let wear = "folds=3 wind=0 fray=.02 notch=.22";
            let mut s = format!(
                "  tube {iron} {},{} {},{} steps=1 sides=7\n",
                show([-0.62 * wide, y, z]),
                neat(r),
                show([0.62 * wide, y, z]),
                neat(r)
            );
            for (mat, w, l, y) in [(&gold, 1., 1., y), (&cloth, 0.84, 0.94, y - 0.04 * wide)] {
                s += &format!(
                    "  banner {mat} {} {} {wear} sag={} at={}\n",
                    neat(w * wide),
                    neat(l * long),
                    neat(sag * w),
                    show([0., y, z])
                );
            }
            for side in [-0.5, 0.5] {
                s += &block(
                    &iron,
                    [side * wide - r, y, z - r],
                    [side * wide + r, 0.05, z + r],
                );
            }
            self.model("Banner", false, &s);
            let half = self.half;
            self.half[0] = x;
            self.posts("Banner");
            self.half = half;
        }
        let body = self.chandelier();
        self.fixtures(&body);
    }

    /// Single stones around an opening, with straight jambs.
    pub(super) fn voussoirs(
        &mut self,
        mat: &str,
        o: Hole,
        inner: f64,
        rim: f64,
        y: [f64; 2],
    ) -> String {
        if self.q == Quality::Blockout || o.rise == 0. {
            return self.frame(mat, o, inner, rim, y);
        }
        let n = 2 * self.q.pick(3, 5, 7);
        let mut s = String::new();
        let (p, q) = (o.curve(4 * n, inner), o.curve(4 * n, inner + rim));
        let stone = |a: usize, b: usize, out: f64| {
            let rings: Vec<_> = (a..=b)
                .map(|i| {
                    let ([x, z], [u, w]) = (p[i], q[i]);
                    vec![
                        [x, y[0] - out, z],
                        [u, y[0] - out, w],
                        [u, y[1], w],
                        [x, y[1], z],
                    ]
                })
                .collect();
            loft(mat, &rings)
        };
        for i in 0..n {
            let out = 0.18 * rim * self.rng.unit();
            s += &stone(4 * i, 4 * i + 4, out);
        }
        let tall = o.spring - o.sill;
        if tall > 0.01 {
            let m = (tall / (2.4 * rim)).round().clamp(1., 12.) as usize;
            for side in [-1., 1.] {
                for k in 0..m {
                    let long = if k % 2 == 0 { 1.45 } else { 1. };
                    let [a, b] =
                        [o.half + inner, o.half + inner + long * rim].map(|x| o.mid + side * x);
                    let z = [k, k + 1].map(|k| o.sill + tall * k as f64 / m as f64);
                    let out = 0.18 * rim * self.rng.unit();
                    s += &block(mat, [a.min(b), y[0] - out, z[0]], [a.max(b), y[1], z[1]]);
                }
            }
        }
        s
    }
    /// The wall above a row of columns.
    fn arcade(&self, mat: &str, l: f64, h: f64, y: [f64; 2], o: Hole) -> String {
        let n = self.q.pick(6, 12, 20);
        let mut rings: Vec<_> = o
            .curve(n, 0.)
            .iter()
            .map(|[x, z]| vec![[*x, y[0], *z], [*x, y[1], *z], [*x, y[1], h], [*x, y[0], h]])
            .collect();
        let edge = |x: f64| {
            vec![
                [x, y[0], o.spring],
                [x, y[1], o.spring],
                [x, y[1], h],
                [x, y[0], h],
            ]
        };
        rings.insert(0, edge(0.));
        rings.push(edge(l));
        loft(mat, &rings)
    }
    fn battlements(&mut self, wall: &str, trim: &str) {
        let h = self.size[2];
        let t = self.thick;
        let tall = (0.09 * h).clamp(0.5, 2.2);
        let back = [0.35 * t, 1.12 * t];
        let (length, end) = (self.bay, self.end_length());
        let mut row = |part: &str, l: f64| {
            let n = (l / (1.5 * tall)).round().clamp(1., 60.);
            let step = l / n;
            let mut s = block(trim, [0., -0.05 * t, h], [l, 1.12 * t, h + 0.16 * tall]);
            s += &block(wall, [0., back[0], h], [l, back[1], h + 0.55 * tall]);
            for i in 0..n as usize {
                let x = (i as f64 + 0.5) * step;
                let [a, b] = [x - 0.3 * step, x + 0.3 * step];
                s += &block(
                    wall,
                    [a, back[0], h + 0.5 * tall],
                    [b, back[1], h + 1.2 * tall],
                );
                let mid = 0.5 * (back[0] + back[1]);
                let (u, z) = (0.04 * step, h + 1.2 * tall);
                let ring = |x: f64| {
                    vec![
                        [x, back[0] - 0.05, z],
                        [x, back[1] + 0.05, z],
                        [x, mid, z + 0.22 * tall],
                    ]
                };
                s += &loft(trim, &[ring(a - u), ring(b + u)]);
            }
            self.model(part, false, &s);
        };
        row("Parapet", length);
        row("Rampart", end);
        self.sides("Parapet");
        self.end("Rampart", true);
        self.end("Rampart", false);
    }
    /// An iron ring with candles on three chains.
    fn chandelier(&self) -> String {
        let [iron, flame, plank] = ["Iron", "Flame", "Plank"].map(|r| self.mat(r));
        let [width, _, h] = self.size;
        let z = self.lamp();
        let r = (0.045 * width).min(0.12 * h).clamp(0.18, 1.6);
        let n = self.q.pick(4, 8, 12);
        let mut s = format!(
            "  hoop {iron} {} {} {} sides={}\n",
            show([0., 0., z]),
            neat(r),
            neat(0.045 * r),
            self.q.pick(12, 24, 40)
        );
        let up = z + 1.4 * r;
        for i in 0..4 {
            let (b, a) = libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64);
            let foot = [a * r, b * r, z];
            s += &beam(&iron, foot, [0., 0., up], 0.03 * r, 0.03 * r);
            if i < 2 {
                s += &beam(&iron, foot, [-a * r, -b * r, z], 0.06 * r, 0.04 * r);
            }
        }
        for i in 0..n {
            let (b, a) = libm::sincos(std::f64::consts::TAU * (i as f64 + 0.5) / n as f64);
            let [x, y] = [a * r, b * r];
            s += &cylinder(&plank, [x, y, z + 0.07 * r], 0.075 * r, 0.05 * r, 10, "");
            s += &cylinder(&flame, [x, y, z + 0.19 * r], 0.035 * r, 0.2 * r, 8, "");
        }
        s += &beam(
            &iron,
            [0., 0., up - 0.02],
            [0., 0., self.ceiling + 0.02],
            0.035 * r,
            0.035 * r,
        );
        s
    }
}
