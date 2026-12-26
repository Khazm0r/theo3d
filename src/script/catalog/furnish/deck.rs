//! Rooms on board of a station: consoles around a central display, bunks,
//! racks for freight and a galley. Its windows begin low and its ends are
//! doors and screens, so low things line the walls and tall ones form blocks
//! in the room.
use super::*;
use goods::decks::*;
use kinds::Laid;

/// What a room of a station is, for those in `decks` that asked for `auto`.
/// The largest one is where the station is steered from.
pub(super) fn guess(wishes: &mut [Wish], decks: &[usize]) {
    const NAMES: [(&str, &str); 22] = [
        ("control", "throne"),
        ("command", "throne"),
        ("bridge", "throne"),
        ("operation", "throne"),
        ("centr", "throne"),
        ("lab", "study"),
        ("server", "library"),
        ("data", "library"),
        ("hydro", "kitchen"),
        ("galley", "kitchen"),
        ("airlock", "guard"),
        ("security", "guard"),
        ("cargo", "store"),
        ("freight", "store"),
        ("hangar", "store"),
        ("dock", "store"),
        ("engine", "workshop"),
        ("reactor", "workshop"),
        ("machine", "workshop"),
        ("lounge", "tavern"),
        ("berth", "dormitory"),
        ("mess", "dining"),
    ];
    // Halls have been told apart by their names before, except for these.
    let area = |w: &Wish| w.floor.size[0] * w.floor.size[1];
    let mut order: Vec<_> = decks.to_vec();
    order.sort_by(|a, b| {
        area(&wishes[*b])
            .total_cmp(&area(&wishes[*a]))
            .then(a.cmp(b))
    });
    let mut open = vec![];
    for i in order {
        let low = wishes[i].name.to_ascii_lowercase();
        if wishes[i].floor.passage {
            continue;
        }
        if let Some((_, kind)) = NAMES.iter().find(|(key, _)| low.contains(key)) {
            wishes[i].kind = kind;
        } else if low.contains("hall") || !kinds::named(&low) {
            open.push(i);
        }
    }
    let usual = [
        "throne",
        "dormitory",
        "study",
        "kitchen",
        "dining",
        "store",
        "workshop",
        "guard",
    ];
    // Rooms with a word of their own, and those that have been decided.
    let mut taken: Vec<_> = (0..wishes.len())
        .filter(|i| !open.contains(i))
        .map(|i| wishes[i].kind)
        .collect();
    let mut turn = 0;
    for i in open {
        wishes[i].kind = if area(&wishes[i]) < 14. {
            "store"
        } else {
            let next = usual.iter().find(|k| !taken.contains(k)).copied();
            next.unwrap_or_else(|| {
                turn += 1;
                ["study", "store", "bedroom"][turn % 3]
            })
        };
        taken.push(wishes[i].kind);
    }
}

/// A thing and its form.
type Part = (&'static str, usize);
const STRAIGHT: [f64; 4] = [0., 90., 180., 270.];

impl Den<'_> {
    /// Fill a room of a station.
    pub(super) fn deck(&mut self, kind: &str) {
        match kind {
            "throne" => self.bridge(),
            "study" => self.laboratory(),
            "library" => self.archive(),
            "store" => self.hold(),
            "treasury" => self.vault(),
            "workshop" => self.plant(),
            "guard" => self.watch(),
            "bedroom" => self.cabin(),
            "dormitory" => self.berths(),
            "kitchen" => self.cookhouse(),
            "dining" => self.mess(),
            "tavern" => self.lounge(),
            "crypt" => self.crypt(),
            "shrine" => self.shrine(),
            "cells" => self.cells(),
            "passage" => self.gangway(),
            "bath" => self.washroom(),
            "camp" => self.outpost(),
            _ => self.spare(),
        }
    }

    /// One part with its back at a wall.
    fn fixed(&mut self, (thing, form): Part, spot: Spot) -> bool {
        let mut g = Group::default();
        let [w, d, _] = goods::shape(thing, form).size;
        let i = g.form(thing, form, [0., -0.5 * d - 0.01], 0.);
        g.used(i);
        self.wall(w, &g, spot)
    }
    /// The way of the longer side, for rows in the room.
    fn way(&self) -> [f64; 2] {
        let across = self.half[0] > self.half[1];
        if across { [0., 180.] } else { [90., 270.] }
    }
    /// Parts side by side and others with their backs to them, somewhere in
    /// the room. Shorter where there is no room for all.
    fn block(&mut self, front: &[Part], back: &[Part], yaws: &[f64], spot: Spot) -> bool {
        for n in (1..=front.len()).rev() {
            let mut g = Group::default();
            for (row, side) in [(front, 0.), (back, 180.)] {
                let row = &row[..n.min(row.len())];
                let wide = |p: &Part| goods::shape(p.0, p.1).size[0] + 0.02;
                let mut x = -0.5 * row.iter().map(wide).sum::<f64>();
                for part in row {
                    let d = goods::shape(part.0, part.1).size[1];
                    let at = turned(side, [x + 0.5 * wide(part), -0.5 * d - 0.005]);
                    let i = g.form(part.0, part.1, at, side);
                    g.used(i);
                    x += wide(part);
                }
            }
            if self.open(&g, yaws, spot) {
                return true;
            }
        }
        false
    }
    /// Consoles in a row, each with its chair.
    fn consoles(&mut self, most: usize, spot: Spot) -> bool {
        for n in (1..=most).rev() {
            let mut g = Group::default();
            self.crew(&mut g, n, 0.);
            if self.wall(1.61 * n as f64, &g, spot) {
                return true;
            }
        }
        false
    }
    fn crew(&mut self, g: &mut Group, n: usize, side: f64) {
        for k in 0..n {
            let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.61;
            g.form("counter", CONSOLE, turned(side, [x, -0.41]), side);
            let at = [x + self.sway(0.12), -1.22 - self.rng.between(0., 0.2)];
            let yaw = 180. + side + self.sway(28.);
            g.seat("chair", turned(side, at), yaw);
        }
    }
    /// Consoles back to back with people on both sides.
    fn desks(&mut self, most: usize, spot: Spot) -> bool {
        let yaws = self.way();
        for n in (1..=most).rev() {
            let mut g = Group::default();
            self.crew(&mut g, n, 0.);
            self.crew(&mut g, n, 180.);
            if self.open(&g, &yaws, spot) {
                return true;
            }
        }
        false
    }
    /// A desk with screens and its chair.
    fn office(&mut self, spot: Spot) -> bool {
        let mut g = Group::default();
        g.form("desk", TERMINAL, [0., -0.385], 0.);
        let at = [-0.1 + self.sway(0.1), -1.15 - self.rng.between(0., 0.15)];
        g.seat("chair", at, 180. + self.sway(30.));
        self.wall(1.5, &g, spot)
    }
    /// The display in the middle with room to walk around it.
    fn display(&mut self, spot: Spot) -> bool {
        let mut g = Group::default();
        g.form("table", PLOT, [0.; 2], 0.);
        for yaw in STRAIGHT {
            g.marks.push((turned(yaw, [0., -1.6]), 0.4));
        }
        self.open(&g, &[0.], spot)
    }
    /// A post with a screen for people who pass by.
    fn guide(&mut self) -> bool {
        self.fixed(("lectern", 0), Spot::Spread)
    }
    /// Boxes of freight side by side, some of them two high.
    fn freight(&mut self, n: usize) -> Group {
        let mut g = Group::default();
        let first = self.chance(0.5);
        for k in 0..n {
            let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.23;
            let form = if first == (k % 3 == 1) {
                FREIGHT_TWO
            } else {
                FREIGHT
            };
            let at = [x, -0.42 - self.rng.between(0., 0.05)];
            let i = g.form("crate", form, at, self.sway(1.));
            if self.chance(0.45) && !self.floor.snap && self.floor.size[2] > 2.6 {
                let mut up = g.items[i].clone();
                up.at[2] = up.shape().size[2];
                up.base = false;
                if self.chance(0.4) {
                    up.form = FREIGHT + FREIGHT_TWO - form;
                }
                g.items.push(up);
            }
        }
        g
    }
    /// Freight along the walls, then a few drums.
    fn stacks(&mut self, n: usize, spot: Spot) {
        for _ in 0..n {
            let most = if self.area() > 40. { 3 } else { 2 };
            for k in (1..=most).rev() {
                let g = self.freight(k);
                if self.wall(1.23 * k as f64, &g, spot) {
                    break;
                }
            }
        }
    }

    /// Where the station is steered from: a command chair before the display,
    /// consoles all around.
    fn bridge(&mut self) {
        let entry = self.entry().map_or(0, |d| d.side);
        let yaw = 90. * entry as f64;
        let mut g = Group::default();
        g.form("table", PLOT, [0., -1.05], 0.);
        let i = g.put("throne", [0., 1.15], 0.);
        g.items[i].seat = true;
        for x in [-1., 1.] {
            g.marks.push(([1.6 * x, -1.05], 0.4));
            g.marks.push(([0.95 * x, 1.05], 0.4));
        }
        if self.area() < 34. || !self.open(&g, &[yaw], Spot::Middle) {
            self.must(|den| {
                let mut g = Group::default();
                let i = g.put("throne", [0., -0.5], 0.);
                g.items[i].seat = true;
                g.marks.push(([0., -1.45], 0.4));
                den.wall(1., &g, Spot::Far) || den.open(&g, &[yaw], Spot::Middle)
            });
        }
        self.consoles(3, Spot::Far);
        for _ in 0..self.many(24.).clamp(1, 14) {
            if !self.consoles(3, Spot::Spread) {
                break;
            }
        }
        for _ in 0..self.many(75.).min(8) {
            if self.area() > 90. {
                self.desks(2, Spot::Spread);
            }
            let racks = [("shelf", DATA), ("shelf", DATA_TWO)];
            let yaws = self.way();
            self.block(&racks, &racks, &yaws, Spot::Spread);
        }
        self.guide();
        self.fixed(("wardrobe", 0), Spot::Corner);
    }
    /// Benches with lenses and samples, desks and computers.
    fn laboratory(&mut self) {
        self.must(|den| den.office(Spot::Far));
        if self.area() > 60. {
            self.display(Spot::Middle);
        }
        let yaws = self.way();
        let bench = [("workbench", 0); 2];
        for k in 0..self.many(30.).clamp(1, 8) {
            let spot = if k == 0 { Spot::Middle } else { Spot::Spread };
            if !self.block(&bench, &bench, &yaws, spot) {
                break;
            }
        }
        for _ in 0..self.many(28.).clamp(1, 8) {
            self.consoles(2, Spot::Spread);
        }
        for _ in 0..self.many(50.).clamp(1, 5) {
            let front = [("shelf", CORE), ("shelf", GARDEN)];
            let back = [("shelf", DATA_TWO), ("shelf", DATA)];
            self.block(&front, &back, &yaws, Spot::Spread);
        }
        if self.area() > 45. {
            self.office(Spot::Spread);
        }
        self.guide();
        self.stacks(1, Spot::Corner);
    }
    /// Alleys of computers, and people who look after them.
    fn archive(&mut self) {
        self.must(|den| den.office(Spot::Far));
        let yaws = self.way();
        let deep = 2. * self.half[0].min(self.half[1]);
        let n = ((deep - 2.6) / 1.22).floor().clamp(1., 4.) as usize;
        // Rows across the room are walked past from one end to the other.
        let yaws = yaws.map(|a| a + 90.);
        for row in 0..self.many(17.).clamp(1, 20) {
            let rack = |k| ("shelf", [DATA, CORE, DATA_TWO][(k + row) % 3]);
            let racks: Vec<_> = (0..n).map(rack).collect();
            if !self.block(&racks, &racks, &yaws, Spot::Spread) {
                break;
            }
        }
        if !self.items.iter().any(|i| i.thing == "shelf") {
            self.must(|den| den.fixed(("shelf", DATA), Spot::Row));
        }
        for _ in 0..self.many(30.).clamp(1, 6) {
            self.consoles(2, Spot::Spread);
        }
        self.guide();
    }
    /// Racks with labelled boxes, freight between them.
    fn hold(&mut self) {
        let yaws = self.way();
        let long = if self.area() > 60. { 3 } else { 2 };
        for row in 0..self.many(24.).clamp(1, 14) {
            let rack = |k| ("shelf", [CARGO, CARGO_TWO, CARGO_THREE][(k + row) % 3]);
            let racks: Vec<_> = (0..long).map(rack).collect();
            let back: Vec<_> = (0..long).rev().map(|k| rack(k + 1)).collect();
            if !self.block(&racks, &back, &yaws, Spot::Spread) {
                break;
            }
        }
        let n = self.many(11.).clamp(2, 20);
        self.stacks(n, Spot::Spread);
        if !self.items.iter().any(|i| i.thing == "crate") {
            let g = self.freight(1);
            self.open(&g, &yaws, Spot::Any);
        }
        let n = self.many(30.).clamp(1, 6);
        self.stores(n, &["barrel", "crate"], Spot::Corner);
        if self.area() > 40. {
            for _ in 0..self.many(40.).clamp(1, 6) {
                let g = self.freight(2);
                self.open(&g, &STRAIGHT, Spot::Spread);
            }
        }
        self.guide();
    }
    /// Finds from outside in trays, kept behind locks.
    fn vault(&mut self) {
        let yaws = self.way();
        for k in 0..self.many(18.).clamp(1, 12) {
            let mut g = Group::default();
            let i = g.put("hoard", [0.; 2], 0.);
            g.used(i);
            let spot = if k == 0 { Spot::Middle } else { Spot::Spread };
            if !self.open(&g, &yaws, spot) {
                break;
            }
        }
        let locks = [("wardrobe", 0); 2];
        for _ in 0..self.many(60.).clamp(1, 5) {
            self.block(&locks, &locks, &yaws, Spot::Spread);
        }
        self.consoles(1, Spot::Far);
        for _ in 0..self.many(11.).clamp(2, 14) {
            if !self.piece("chest", &[], Spot::Spread) {
                break;
            }
        }
        self.guide();
        self.stacks(1, Spot::Corner);
    }
    /// A machine that prints parts, a robot that takes them, and benches.
    fn plant(&mut self) {
        let mut g = Group::default();
        let i = g.form("stove", PRINTER, [0., -0.46], 0.);
        g.used(i);
        g.put("anvil", [1.25, -0.5], self.sway(20.));
        if !self.wall(3.2, &g, Spot::Far) {
            // It stands before the end of the room and looks to the entrance.
            let entry = self.doors.first().copied();
            let far = entry.map_or(2, |d| (d.side + 2) % 4);
            let spot = Spot::Near(self.at_wall(far, 0., 1.4));
            let yaw = 90. * ((far + 2) % 4) as f64;
            if !self.open(&g, &[yaw], spot) {
                self.fixed(("stove", PRINTER), Spot::Any);
            }
        }
        let yaws = self.way();
        let bench = [("workbench", 0); 2];
        for _ in 0..self.many(30.).clamp(1, 8) {
            if !self.block(&bench, &bench, &yaws, Spot::Spread) {
                break;
            }
        }
        if !self.items.iter().any(|i| i.thing == "workbench") {
            self.must(|den| den.fixed(("workbench", 0), Spot::Any));
        }
        let rack = [("shelf", CARGO), ("shelf", CARGO_TWO)];
        for _ in 0..self.many(50.).clamp(1, 5) {
            self.block(&rack, &rack, &yaws, Spot::Spread);
        }
        self.consoles(2, Spot::Spread);
        let n = self.many(16.).clamp(1, 8);
        self.stacks(n, Spot::Spread);
        for _ in 0..self.many(60.).clamp(1, 3) {
            let mut g = Group::default();
            g.put("anvil", [0.; 2], 0.);
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        self.stores(1, &["barrel"], Spot::Corner);
    }
    /// Suits and lockers beside the way out, and a watch at its screens.
    fn watch(&mut self) {
        let yaws = self.way();
        let front = [("rack", 0), ("wardrobe", 0)];
        let back = [("wardrobe", 0), ("rack", 0)];
        let mut done = false;
        for _ in 0..self.many(34.).clamp(1, 6) {
            done |= self.block(&front, &back, &yaws, Spot::Spread);
        }
        if !done {
            self.must(|den| den.fixed(("rack", 0), Spot::Spread));
        }
        self.consoles(3, Spot::Far);
        for _ in 0..self.many(40.).min(5) {
            self.consoles(2, Spot::Spread);
        }
        if self.area() > 22. {
            let mut g = self.tables(1, "stool", Laid::Drinks);
            bare(&mut g);
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        self.piece("bench", &[], Spot::Spread);
        self.piece("chest", &[], Spot::Any);
        let n = self.many(34.).clamp(1, 4);
        self.stacks(n, Spot::Spread);
        self.guide();
    }
    /// A bunk whose lockers stand along one of its sides.
    fn bunk(&mut self, twice: bool) -> Group {
        let mut g = Group::default();
        for side in if twice { &[0., 180.][..] } else { &[0.] } {
            let i = g.form("bed", BUNK, turned(*side, [0.32, -1.1]), *side);
            g.items[i].seat = true;
            g.marks.push((turned(*side, [1.35, -1.3]), 0.4));
            let i = g.put("wardrobe", turned(*side, [-0.55, -0.67]), side - 90.);
            g.used(i);
        }
        g
    }
    fn bunks(&mut self, n: usize) -> usize {
        let mut done = 0;
        let yaws = self.way();
        let turned = yaws.map(|a| a + 90.);
        while done < n {
            let two = self.bunk(true);
            if n - done > 1 && self.open(&two, &yaws, Spot::Spread) {
                done += 2;
                continue;
            }
            let one = self.bunk(false);
            if !self.wall(1.75, &one, Spot::Any)
                && !self.open(&one, &yaws, Spot::Spread)
                && !self.open(&one, &turned, Spot::Spread)
            {
                break;
            }
            done += 1;
        }
        done
    }
    /// The room of an officer or two.
    fn cabin(&mut self) {
        let n = self.many(40.).clamp(1, 3);
        for k in 0..n {
            let g = self.bed(true);
            let spot = if k == 0 { Spot::Far } else { Spot::Spread };
            let mut g = Group {
                items: g.items.into_iter().filter(|i| i.thing != "book").collect(),
                ..g
            };
            bare(&mut g);
            if !self.wall(2.2, &g, spot) {
                let g = self.bed(false);
                self.wall(1.15, &g, spot);
            }
        }
        let n = self.many(55.).clamp(1, 4);
        let done = self.bunks(n);
        if done == 0 {
            self.fixed(("wardrobe", 0), Spot::Any);
        }
        self.office(Spot::Spread);
        if self.area() > 34. {
            let mut g = self.round("chair");
            bare(&mut g);
            g.rug("rug", [0.; 2], 90.);
            self.open(&g, &STRAIGHT, Spot::Spread);
            let yaws = self.way();
            let green = [("shelf", GARDEN)];
            self.block(&green, &[("wardrobe", 0)], &yaws, Spot::Spread);
        }
        for _ in 0..self.many(30.).clamp(1, 4) {
            let thing = if self.chance(0.6) { "chest" } else { "bench" };
            self.piece(thing, &[], Spot::Spread);
        }
    }
    /// Bunks for a crew.
    fn berths(&mut self) {
        let n = self.many(11.).clamp(2, 24);
        if self.bunks(n) == 0 {
            self.must(|den| {
                let g = den.bed(false);
                den.wall(1.15, &g, Spot::Any)
            });
        }
        for _ in 0..self.many(50.).clamp(1, 3) {
            let mut g = self.tables(1, "stool", Laid::Drinks);
            bare(&mut g);
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        for _ in 0..self.many(16.).clamp(1, 8) {
            let thing = if self.chance(0.5) { "chest" } else { "bench" };
            self.piece(thing, &[], Spot::Spread);
        }
        self.guide();
    }
    /// Warm plates, a cold store and a basin in one run, green beds beside.
    fn cookhouse(&mut self) {
        let run = |parts: &[Part]| {
            let wide = |p: &Part| goods::shape(p.0, p.1).size[0] + 0.01;
            let all: f64 = parts.iter().map(wide).sum();
            let mut g = Group::default();
            let mut x = -0.5 * all;
            for p in parts {
                let d = goods::shape(p.0, p.1).size[1];
                let i = g.form(p.0, p.1, [x + 0.5 * wide(p), -0.5 * d - 0.01], 0.);
                g.used(i);
                x += wide(p);
            }
            (all, g)
        };
        let [hob, basin, cold] = [("stove", 0), ("counter", GALLEY), ("wardrobe", TOWER)];
        self.must(|den| {
            [
                &[cold, hob, basin, cold][..],
                &[basin, hob, cold],
                &[hob, basin],
                &[hob],
            ]
            .iter()
            .any(|parts| {
                let (wide, g) = run(parts);
                den.wall(wide, &g, Spot::Far)
            })
        });
        let yaws = self.way();
        for k in 0..self.many(34.).clamp(1, 5) {
            let front = [basin, ("counter", 0)];
            let back = [("counter", 0), basin];
            let spot = if k == 0 { Spot::Middle } else { Spot::Spread };
            self.block(&front, &back, &yaws, spot);
        }
        for _ in 0..self.many(34.).clamp(1, 5) {
            let green = [("shelf", GARDEN); 2];
            self.block(&green, &green, &yaws, Spot::Spread);
        }
        for _ in 0..self.many(40.).clamp(1, 4) {
            self.fixed(basin, Spot::Spread);
        }
        if self.area() > 40. {
            let mut g = self.tables(1, "stool", Laid::Work);
            bare(&mut g);
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        let n = self.many(26.).clamp(1, 5);
        self.stacks(n, Spot::Spread);
    }
    /// Long tables, a counter for food and green between them.
    fn mess(&mut self) {
        let [a, b] = self.half;
        let long = ((2. * a.max(b) - 4.) / 1.8).floor().clamp(1., 4.) as usize;
        let yaw = if a > b { 0. } else { 90. };
        let mut spot = Spot::Middle;
        for _ in 0..self.many(34.).clamp(1, 9) {
            let done = (1..=long).rev().any(|n| {
                let seats = if n > 2 { "bench" } else { "chair" };
                let mut g = self.tables(n, seats, Laid::Meal);
                bare(&mut g);
                self.open(&g, &[yaw], spot)
            });
            if !done {
                break;
            }
            spot = Spot::Spread;
        }
        let yaws = self.way();
        let [basin, cold] = [("counter", GALLEY), ("wardrobe", TOWER)];
        self.block(&[cold, basin], &[("shelf", GARDEN); 2], &yaws, Spot::Spread);
        for _ in 0..self.many(60.).min(4) {
            let green = [("shelf", GARDEN); 2];
            self.block(&green, &green, &yaws, Spot::Spread);
        }
        self.sideboard(2, &["plate", "bowl", "cup", "cup"], Spot::Spread);
        for _ in 0..self.many(30.).clamp(1, 6) {
            self.piece("bench", &[], Spot::Spread);
        }
        self.guide();
    }
    /// A bar and small tables, with plants between them.
    fn lounge(&mut self) {
        self.must(|den| {
            let long = if den.area() > 60. { 3 } else { 2 };
            (1..=long).rev().any(|n| {
                let mut g = Group::default();
                for k in 0..n {
                    let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.61;
                    let i = g.put("counter", [x, -2.05], 0.);
                    for u in [-0.5, 0.05, 0.5] {
                        let small = if den.chance(0.7) { "cup" } else { "bowl" };
                        let (at, yaw) = ([u + den.sway(0.1), den.sway(0.1)], den.sway(180.));
                        den.top(&mut g, i, small, at, yaw);
                    }
                    for u in [-0.4, 0.4] {
                        let at = [x + u + den.sway(0.06), -2.68 - den.rng.between(0., 0.1)];
                        g.seat("stool", at, den.sway(40.));
                    }
                    g.form("counter", GALLEY, [x, -0.36], 0.);
                }
                g.marks.push(([0., -1.2], 0.45));
                den.wall(1.61 * n as f64, &g, Spot::Far)
            })
        });
        let yaws = self.way();
        for _ in 0..self.many(50.).clamp(1, 5) {
            let green = [("shelf", GARDEN); 2];
            self.block(&green, &green, &yaws, Spot::Spread);
        }
        let mut misses = 0;
        for _ in 0..self.many(10.).clamp(1, 26) {
            let mut g = match (self.rng.unit() * 3.) as usize {
                0 => self.tables(1, "chair", Laid::Drinks),
                1 => self.round("chair"),
                _ => self.round("stool"),
            };
            bare(&mut g);
            misses += usize::from(!self.open(&g, &STRAIGHT, Spot::Spread));
            if misses > 3 {
                break;
            }
        }
        for _ in 0..self.many(24.).clamp(1, 6) {
            self.piece("bench", &[], Spot::Spread);
        }
        self.guide();
    }
    /// A camp around a heater, with freight and, where there are no tents,
    /// bunks.
    fn outpost(&mut self) {
        self.camp();
        if !self.items.iter().any(|i| i.thing == "tent") {
            let n = self.many(30.).clamp(1, 6);
            self.bunks(n);
        }
        for _ in 0..self.many(26.).clamp(1, 8) {
            let g = self.freight(2);
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        self.consoles(1, Spot::Far);
        self.guide();
    }
    fn gangway(&mut self) {
        for _ in 0..self.many(7.).clamp(1, 16) {
            match (self.rng.unit() * 5.) as usize {
                0 => self.guide(),
                1 => self.piece("bench", &[], Spot::Spread),
                2 => self.piece("chest", &[], Spot::Spread),
                3 => self.fixed(("wardrobe", 0), Spot::Spread),
                _ => {
                    let g = self.freight(1);
                    self.wall(1.23, &g, Spot::Spread)
                }
            };
        }
    }
    fn spare(&mut self) {
        let n = self.many(26.).clamp(1, 6);
        self.stacks(n, Spot::Corner);
        for _ in 0..self.many(40.).clamp(1, 5) {
            let mut g = Group::default();
            let thing = ["stool", "chair", "barrel"];
            g.put(thing[(self.rng.unit() * 3.) as usize], [0.; 2], 0.);
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
        self.guide();
    }
}
/// Tables on board carry no lamps of their own.
pub(super) fn bare(g: &mut Group) {
    g.items.retain(|i| i.thing != "candle");
}
