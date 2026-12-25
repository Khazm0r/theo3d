//! Pale marble: fluted columns on stepped bases below an entablature, niches
//! between flat pilasters, a coffered ceiling and a dais at the far end.
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "temple",
    prefix: "ThTemple",
    arch: "round",
    roof: "beams",
    windows: "none",
    bay: 0.24,
    columns: 9.,
    thick: [0.04, 0.6, 1.8],
    lamp: ("fff0d6", 0.7),
    materials: r#"mat ThTempleWall e4dccb detail=marble contrast=.3 rough=.5 smooth=34
mat ThTempleTrim f0eadd detail=marble contrast=.25 rough=.42 smooth=34
mat ThTempleColumn eee7d9 detail=marble contrast=.3 rough=.44 smooth=24
mat ThTempleFloor ded4c1 detail=marble rough=.24 smooth=30
mat ThTempleInlay a07c6b detail=marble rough=.22 smooth=30
mat ThTempleCoffer 5d7f8c detail=plaster rough=.7 smooth=30
mat ThTempleGold d3a14a detail=metal metal=.55 bump=.2 rough=.32
mat ThTempleFlame ffcf80 glow=5,2.5,.7 rough=.4"#,
    hooks: Hooks {
        doorway: Some(|kit, s| kit.temple_doorway(s)),
        facade: Some(|kit, s| kit.temple_facade(s)),
        corner: Some(|kit, s| kit.temple_corner(s)),
        eaves: Some(|kit, s| kit.temple_eaves(s)),
        gable: Some(|kit, s| kit.temple_gable(s)),
        roof: Some(|kit, s| kit.temple_roof(s)),
        rail: Some(|kit, long| kit.temple_rail(long)),
        side: Some(|k, d| k.temple_side(d)),
        materials: outside::MATERIALS,
        terrace: true,
        ..Hooks::NONE
    },
};

impl Kit<'_> {
    pub(super) fn temple(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let [wall, trim, floor, inlay, coffer, gold] =
            ["Wall", "Trim", "Floor", "Inlay", "Coffer", "Gold"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let hero = self.q == Quality::Hero;
        let depth = (0.03 * width).clamp(0.14, 0.9).min(0.08 * height);
        match self.roof {
            "beams" => {
                self.top = height + depth;
                self.ceiling = height + depth;
            }
            "pitched" => {
                self.pitched(&coffer, &trim, &wall, depth);
            }
            _ => {}
        }
        let top = self.top;
        let free = top.min(height);

        // Smooth ashlar with thin joints, above tall slabs at the foot.
        let relief = if fine { 0.012 } else { 0. };
        let ashlar = Courses {
            height: (0.055 * height).clamp(0.28, 1.1),
            length: 2.6 * (0.055 * height).clamp(0.28, 1.1),
            relief,
            bevel: 0.012,
            rough: 0.,
        };
        let foot = (0.12 * free).clamp(0.4, 1.8);
        let shaft = (0.075 * bay).min(0.05 * width).clamp(0.12, 0.55);
        // Without windows each bay holds a niche instead.
        let hole = self.window(0.42 * bay, 0.2, 0.74);
        let sill = foot + 0.02;
        let niche = (hole.is_none() && fine).then(|| {
            Hole::new(
                "round",
                0.5 * bay,
                (0.4 * bay).min(0.24 * free),
                sill,
                0.6 * free,
            )
        });
        let inner = 0.55 * t;
        let mut body = self.wall(&wall, bay, top, [relief, t], hole, 0.);
        if let Some(o) = niche {
            body = self.wall(&wall, bay, top, [relief, inner], Some(o), 0.)
                + &block(&wall, [0., inner, 0.], [bay, t, top]);
        }
        self.model("Bay", true, &body);
        self.sides("Bay");
        let rim = (0.035 * bay).clamp(0.05, 0.22);
        let opening = hole.or(niche);
        if fine {
            let cut = opening.map(|h| (h, 0.6 * rim));
            let mut s = self.courses(&[&wall], bay, [foot, top], cut, &ashlar);
            s += &block(&trim, [0., -0.02, 0.], [bay, relief + 0.02, foot - 0.08]);
            s += &block(&trim, [0., -0.055, foot - 0.09], [bay, relief + 0.02, foot]);
            s += &block(&trim, [0., -0.06, 0.], [bay, 0., 0.22 * foot]);
            if let Some(h) = opening {
                let mut open = h;
                open.sill = h.sill.max(foot);
                s += &self.frame(&trim, open, -0.005, rim, [-0.035, relief + 0.02]);
                s += &self.frame(
                    &trim,
                    open,
                    rim - 0.006,
                    0.45 * rim,
                    [-0.065, relief + 0.02],
                );
                s += &block(
                    &trim,
                    [h.mid - h.half - 1.7 * rim, -0.09, h.sill - 0.09],
                    [h.mid + h.half + 1.7 * rim, 0.5 * inner, h.sill + 0.005],
                );
            }
            if let Some(h) = niche {
                s += &self.urn(&gold, &trim, h, 0.27 * t);
            }
            if hero {
                // A row of small blocks below the cornice.
                let k = 0.03 * free;
                let n = (bay / (1.5 * k)).round().clamp(3., 24.) as usize;
                let step = bay / n as f64;
                let z = free - 0.085 * free;
                s += &format!(
                    "  box {trim} {} {} repeat={n} by={}\n",
                    show([0.5 * step, -0.03, z]),
                    show([0.56 * step, 0.1, 0.62 * k]),
                    show([step, 0., 0.])
                );
            }
            self.model("Face", false, &s);
            self.sides("Face");
        }
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.7 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }
        // Cornice in three steps, around the whole room.
        let step = 0.022 * free;
        let cornice = |[a, b]: [f64; 2]| {
            let mut s = String::new();
            for (i, out) in [0.035, 0.08, 0.13].into_iter().enumerate() {
                let lo = free - (3 - i) as f64 * step;
                s += &block(
                    &trim,
                    [a, -out * t.max(0.8), lo],
                    [b, relief + 0.02, lo + step],
                );
            }
            let z = free - 6.4 * step;
            s + &block(&trim, [a, -0.03, z], [b, relief + 0.02, z + 0.4 * step])
        };
        let body = cornice([0., bay]);
        self.model("Cornice", false, &body);
        self.sides("Cornice");

        // Flat pilasters between the bays.
        let lower = free - 6.4 * step;
        let mut s = String::new();
        for (w, out, lo, hi) in [
            (1.25, 0.62, 0., 0.3 * foot),
            (1.12, 0.5, 0.3 * foot, 0.42 * foot),
            (1., 0.36, 0.42 * foot, lower),
            (1.1, 0.46, lower - 1.5 * step, lower - 1.1 * step),
            (1.22, 0.56, lower - 0.6 * step, lower),
        ] {
            let w = 0.5 * w * shaft;
            s += &block(&trim, [-w, -out * shaft, lo], [w, 0.05, hi]);
        }
        self.model("Pilaster", false, &s);
        self.posts("Pilaster");

        // Ends. The gate is tall, with a moulded frame and a hood.
        let l = self.end_length();
        let high = self.ends_top();
        let mut gate = self.door(0.2, 1.3, 5.6, 2.1);
        gate.half = gate.half.min(0.36 * width);
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Back", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let body = self.wall(&wall, l, high, [relief, t], o, 0.);
            self.model(part, true, &body);
            let mut s = String::new();
            let rim = (0.17 * gate.half).clamp(0.12, 0.5);
            if fine {
                let cut = o.map(|h| (h, 0.6 * rim));
                s += &self.courses(&[&wall], l, [0., high], cut, &ashlar);
            }
            // A gate that reaches into the cornice interrupts it.
            match o.filter(|o| o.top() + rim > lower) {
                None => s += &cornice([0., l]),
                Some(o) => {
                    let a = o.half + 0.5 * rim;
                    s += &(cornice([0., o.mid - a]) + &cornice([o.mid + a, l]));
                }
            }
            if open {
                s += &self.frame(&trim, gate, -0.01, rim, [-0.05, t + 0.05]);
                s += &self.frame(&trim, gate, 0.8 * rim, 0.45 * rim, [-0.1, 0.05]);
                let z = gate.top() + 1.6 * rim;
                let a = gate.half + 1.9 * rim;
                let mid = gate.mid;
                if z + 1.2 * rim < lower {
                    s += &block(&trim, [mid - a, -0.14, z], [mid + a, 0.05, z + 0.35 * rim]);
                    s += &block(
                        &trim,
                        [mid - a - 0.3 * rim, -0.24, z + 0.34 * rim],
                        [mid + a + 0.3 * rim, 0.05, z + 0.7 * rim],
                    );
                }
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                self.end(faced, near);
            }
        }

        // Large slabs in two tones.
        self.slab(&trim);
        if fine {
            let stone = (width / 9.).clamp(0.5, 3.2);
            let nx = 2 * ((width / stone / 2.).round() as usize).clamp(1, 8) + 1;
            let ny = 2 * ((bay / stone / 2.).round() as usize).clamp(1, 4);
            let [dx, dy] = [width / nx as f64, bay / ny as f64];
            let mut s = String::new();
            for i in 0..nx {
                for j in 0..ny {
                    let mat = if (i + j) % 2 == 0 { &floor } else { &inlay };
                    let at = [i as f64 * dx - 0.5 * width, j as f64 * dy];
                    s += &block(
                        mat,
                        [at[0] + 0.003, at[1] + 0.003, -0.12],
                        [at[0] + dx - 0.003, at[1] + dy - 0.003, 0.],
                    );
                }
            }
            self.model("Paving", false, &s);
            self.bays("Paving", 0., 0.);
        }

        let crown = self.crown(0.);
        if self.columns > 0 {
            self.colonnade(crown, &trim, &gold);
        }

        match self.roof {
            "beams" => {
                let out = self.half[0] + t;
                let cells = (width / bay).round().clamp(2., 9.) as usize;
                let cells = cells + usize::from(cells % 2 == 0);
                let dx = width / cells as f64;
                let r = (0.09 * dx.min(bay)).max(0.05);
                let [z, up] = [height, top];
                let mut s = String::new();
                for i in 0..=cells {
                    let x = i as f64 * dx - 0.5 * width;
                    s += &block(&trim, [x - r, 0., z], [x + r, bay, up + 0.02]);
                }
                for y in [[0., r], [bay - r, bay]] {
                    s += &block(
                        &trim,
                        [0.02 - out, y[0], z + 0.004],
                        [out - 0.02, y[1], up + 0.02],
                    );
                }
                if fine {
                    let hole = |x: f64, r: f64, w: f64, low: f64| {
                        let [a, b, c, d] = [x + r, x + dx - r, r, bay - r];
                        block(&trim, [a, c, low], [a + w, d, up + 0.02])
                            + &block(&trim, [b - w, c, low], [b, d, up + 0.02])
                            + &block(&trim, [a, c, low], [b, c + w, up + 0.02])
                            + &block(&trim, [a, d - w, low], [b, d, up + 0.02])
                    };
                    for i in 0..cells {
                        let x = i as f64 * dx - 0.5 * width;
                        s += &hole(x, r, 0.7 * r, z + 0.4 * depth);
                        if hero {
                            s += &hole(x, 1.7 * r - 0.01, 0.6 * r, z + 0.72 * depth);
                        }
                        let k = (0.13 * dx.min(bay)).max(0.03);
                        let at = [x + 0.5 * dx, 0.5 * bay, up - 0.08 * k];
                        let sides = [self.q.pick(8, 12, 20), self.q.pick(6, 8, 10)];
                        s += &pebble(&gold, at, [k, 0.4 * k], sides);
                    }
                }
                s += &block(&coffer, [-out, 0., up], [out, bay, up + 0.25]);
                self.model("Roof", false, &s);
                self.bays("Roof", 0., 0.);
                self.cap(&trim, up, up + 0.24);
            }
            "pitched" => {
                let half = self.half[0];
                let b = 0.4 * depth;
                let s = block(&trim, [-half - 0.1, -b, height], [half + 0.1, b, top]);
                self.model("Truss", false, &s);
                self.lines("Truss", 0., 0.);
            }
            "vault" => self.vault(&[&wall], &trim),
            "flat" => self.lid(&wall),
            _ => self.coping(&trim, 0.04 * height, 0.12),
        }

        // A dais at the far end, where no door needs the way.
        if self.doors < 2 && width >= 5. && self.size[1] >= 8. {
            let deep = (0.1 * self.size[1]).clamp(0.9, 7.);
            let wide = 0.21 * width;
            // Steps this low carry a walking figure without a ramp.
            let (n, rise) = (4, 0.08);
            let mut s = String::new();
            for i in 0..n {
                let k = (n - 1 - i) as f64 * (0.09 * deep).clamp(0.16, 0.42);
                let z = i as f64 * rise;
                let y = self.half[1];
                let mat = if i + 1 == n { &floor } else { &trim };
                s += &block(
                    mat,
                    [
                        -wide - k,
                        y - deep - k,
                        if i == 0 { -0.01 } else { z - 0.01 },
                    ],
                    [wide + k, y - 0.02, z + rise],
                );
            }
            self.model("Dais", true, &s);
            self.text += &self.site.put("Dais", 0., 0., 0.);
            let body = self.brazier(&gold, (0.05 * width).clamp(0.3, 1.2).min(0.13 * height));
            self.model("Brazier", true, &body);
            for x in [-0.86, 0.86] {
                self.text += &self
                    .site
                    .put("Brazier", x * wide, self.half[1] - 0.6 * deep, 0.);
            }
        }
        let body = self.bowl(&gold);
        self.fixtures(&body);
    }

    /// Fluted shafts on stepped bases, scrolls, and the entablature above.
    fn colonnade(&mut self, crown: f64, trim: &str, gold: &str) {
        let bay = self.bay;
        let shaft = self.mat("Column");
        // The entablature lies over the capitals.
        let deep = (0.13 * crown).min(0.5 * bay);
        let up = crown - deep;
        let r = (0.058 * up)
            .min(0.17 * bay)
            .clamp(0.12, 0.05 * self.size[0].max(8.));
        let base = 1.15 * r;
        let cap = 1.05 * r;
        let n = self.q.pick(12, 18, 24);
        let k = self.q.pick(1, 3, 5);
        let count = if k == 1 { n } else { n * k };
        // Slightly fuller in the lower third.
        let levels: &[[f64; 2]] = &[
            [0., 1.],
            [0.012, 0.965],
            [0.33, 0.95],
            [0.7, 0.885],
            [0.985, 0.82],
            [1., 0.86],
        ];
        let [low, high] = [base, up - cap];
        let rings: Vec<_> = levels
            .iter()
            .enumerate()
            .map(|(j, [f, w])| {
                let edge = j == 0 || j + 1 == levels.len();
                (0..count)
                    .map(|i| {
                        let phase = (i % k) as f64 / k as f64;
                        let cut = if edge || k == 1 {
                            0.
                        } else {
                            0.1 * (std::f64::consts::PI * phase).sin().sqrt()
                        };
                        let (b, a) = libm::sincos(std::f64::consts::TAU * i as f64 / count as f64);
                        let q = r * w * (1. - cut);
                        [a * q, b * q, low + f * (high - low)]
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut s = loft(&shaft, &rings);
        for (w, z0, z1) in [(1.62, 0., 0.3), (1.46, 0.29, 0.56)] {
            let w = w * r;
            s += &block(trim, [-w, -w, z0 * r], [w, w, z1 * r]);
        }
        let sides = self.q.pick(12, 24, 40);
        let ring = [
            [0.05, 0.55],
            [1.36, 0.55],
            [1.42, 0.64],
            [1.36, 0.74],
            [1.14, 0.78],
            [1.12, 0.88],
            [1.2, 0.93],
            [1.22, 1.02],
            [1.12, 1.1],
            [1.02, 1.16],
            [0.05, 1.16],
        ];
        s += &lathe(trim, [0.; 3], &ring.map(|[a, z]| [a * r, z * r]), sides);
        let head = [
            [0.05, 0.],
            [0.84, 0.],
            [0.92, 0.05],
            [0.84, 0.1],
            [0.84, 0.32],
            [1.16, 0.66],
            [1.16, 0.78],
            [0.05, 0.78],
        ];
        s += &lathe(
            trim,
            [0., 0., high - 0.02 * r],
            &head.map(|[a, z]| [a * r, z * r]),
            sides,
        );
        let w = 1.24 * r;
        s += &block(trim, [-w, -w, up - 0.24 * r], [w, w, up + 0.01]);
        if self.q != Quality::Blockout {
            // Scrolls face the nave and the aisle.
            let z = high + 0.56 * r;
            for x in [-1.05, 1.05] {
                s += &cylinder(
                    trim,
                    [0., x * r, z],
                    0.36 * r,
                    2.2 * r,
                    sides / 2,
                    " angle=0,90,0",
                );
                s += &cylinder(
                    trim,
                    [0., x * r, z],
                    0.25 * r,
                    2.28 * r,
                    sides / 2,
                    " angle=0,90,0",
                );
                s += &cylinder(
                    gold,
                    [0., x * r, z],
                    0.09 * r,
                    2.36 * r,
                    10,
                    " angle=0,90,0",
                );
            }
        }
        self.model("Column", true, &s);
        let a = 0.95 * r;
        let z = |f: f64| up + f * deep;
        let mut s = String::new();
        for (w, lo, hi) in [
            (1., 0., 0.26),
            (1.07, 0.25, 0.42),
            (0.98, 0.41, 0.78),
            (1.22, 0.77, 0.86),
            (1.45, 0.85, 1.),
        ] {
            s += &block(trim, [-w * a, 0., z(lo)], [w * a, bay, z(hi)]);
        }
        self.model("Beam", true, &s);
        let mut parts = vec!["Beam"];
        if self.q != Quality::Blockout {
            // Slotted blocks on the frieze.
            let n = (bay / (0.42 * deep)).round().clamp(3., 9.) as usize;
            let step = bay / n as f64;
            let mut s = String::new();
            for x in [-1., 1.] {
                for i in 0..n {
                    for j in [-1., 0., 1.] {
                        let y = (i as f64 + 0.5) * step + 0.15 * step * j;
                        let [p, q] = [x * 0.9 * a, x * 1.06 * a];
                        s += &block(
                            trim,
                            [p.min(q), y - 0.055 * step, z(0.42)],
                            [p.max(q), y + 0.055 * step, z(0.77)],
                        );
                    }
                }
            }
            self.model("Frieze", false, &s);
            parts.push("Frieze");
        }
        for x in [-self.aisle, self.aisle] {
            self.lines("Column", x, 0.);
            for part in &parts {
                self.bays(part, x, 0.);
            }
        }
    }
    /// A vessel on a low plinth inside a niche.
    fn urn(&self, gold: &str, trim: &str, o: Hole, y: f64) -> String {
        let r = (0.52 * o.half)
            .min(0.24 * (o.top() - o.sill))
            .min(0.42 * self.thick);
        let h = 0.35 * r;
        let y = y + 0.02;
        let mut s = block(
            trim,
            [o.mid - 0.8 * r, y - 0.8 * r, o.sill - 0.01],
            [o.mid + 0.8 * r, y + 0.8 * r, o.sill + h],
        );
        let line = [
            [0.03, 0.],
            [0.5, 0.],
            [0.5, 0.1],
            [0.22, 0.24],
            [0.2, 0.4],
            [0.62, 0.8],
            [0.86, 1.35],
            [0.82, 1.7],
            [0.5, 2.],
            [0.36, 2.16],
            [0.36, 2.4],
            [0.56, 2.52],
            [0.5, 2.56],
            [0.03, 2.56],
        ];
        s += &lathe(
            gold,
            [o.mid, y, o.sill + h - 0.005],
            &line.map(|p| p.map(|v| v * r)),
            self.q.pick(8, 18, 32),
        );
        s
    }
    fn brazier(&self, gold: &str, r: f64) -> String {
        let flame = self.mat("Flame");
        let line = [
            [0.03, 0.],
            [0.6, 0.],
            [0.6, 0.12],
            [0.2, 0.3],
            [0.14, 0.6],
            [0.22, 0.95],
            [0.14, 1.3],
            [0.16, 1.9],
            [0.5, 2.1],
            [0.95, 2.45],
            [1., 2.7],
            [0.9, 2.7],
            [0.8, 2.5],
            [0.03, 2.4],
        ];
        let at = [0., 0., 0.31];
        lathe(
            gold,
            at,
            &line.map(|p| p.map(|v| v * r)),
            self.q.pick(10, 20, 36),
        ) + &format!(
            "  orb {flame} {} {} sides=12\n",
            show([0., 0., at[2] + 2.55 * r]),
            show([0.72 * r, 0.72 * r, 0.2 * r])
        )
    }
    /// A shallow bowl of light on three rods.
    fn bowl(&self, gold: &str) -> String {
        let [width, _, h] = self.size;
        let r = (0.035 * width).min(0.1 * h).clamp(0.16, 1.2);
        let z = self.lamp();
        let line = [
            [0.03, 0.],
            [0.3, 0.03],
            [0.75, 0.2],
            [1., 0.5],
            [1.06, 0.5],
            [1.06, 0.6],
            [0.94, 0.6],
            [0.7, 0.32],
            [0.03, 0.16],
        ];
        let mut s = lathe(
            gold,
            [0., 0., z],
            &line.map(|p| p.map(|v| v * r)),
            self.q.pick(10, 24, 40),
        );
        let at = [0., 0., z + 0.36 * r];
        s += &pebble(&self.mat("Flame"), at, [0.68 * r, 0.16 * r], [14, 6]);
        let up = z + 2.4 * r;
        for i in 0..3 {
            let (b, a) = libm::sincos(std::f64::consts::TAU * i as f64 / 3.);
            s += &beam(
                gold,
                [a * r, b * r, z + 0.55 * r],
                [0., 0., up],
                0.035 * r,
                0.035 * r,
            );
        }
        s + &beam(
            gold,
            [0., 0., up - 0.02],
            [0., 0., self.ceiling + 0.02],
            0.045 * r,
            0.045 * r,
        )
    }
}
/// A round flat body, turned. The search for free doorways reads the size of an
/// orb as a point near the floor and would take the whole part away.
fn pebble(mat: &str, at: [f64; 3], [r, h]: [f64; 2], [sides, rings]: [usize; 2]) -> String {
    let line: Vec<_> = (0..=rings)
        .map(|i| {
            let (s, c) = libm::sincos(std::f64::consts::PI * i as f64 / rings as f64);
            [r * s.max(0.02), -h * c]
        })
        .collect();
    lathe(mat, at, &line, sides)
}
