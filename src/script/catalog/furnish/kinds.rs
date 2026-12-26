//! What belongs into each kind of room. Groups are built around their main
//! piece, then the room looks for a place where all ways stay open.
use super::*;

/// Pieces that carry others.
pub(super) const SURFACES: [&str; 8] = [
    "table",
    "counter",
    "desk",
    "stand",
    "crate",
    "workbench",
    "chest",
    "altar",
];

const NAMES: [(&str, &str); 53] = [
    ("kitchen", "kitchen"),
    ("bakery", "kitchen"),
    ("scullery", "kitchen"),
    ("tavern", "tavern"),
    ("inn", "tavern"),
    ("bar", "tavern"),
    ("pub", "tavern"),
    ("taproom", "tavern"),
    ("throne", "throne"),
    ("court", "throne"),
    ("audience", "throne"),
    ("treasur", "treasury"),
    ("vault", "treasury"),
    ("hoard", "treasury"),
    ("crypt", "crypt"),
    ("tomb", "crypt"),
    ("grave", "crypt"),
    ("shrine", "shrine"),
    ("chapel", "shrine"),
    ("prison", "cells"),
    ("dungeon", "cells"),
    ("gaol", "cells"),
    ("dorm", "dormitory"),
    ("barrack", "dormitory"),
    ("bunk", "dormitory"),
    ("crew", "dormitory"),
    ("ward", "dormitory"),
    ("bed", "bedroom"),
    ("chamber", "bedroom"),
    ("solar", "bedroom"),
    ("cabin", "bedroom"),
    ("quarters", "bedroom"),
    ("librar", "library"),
    ("archive", "library"),
    ("stud", "study"),
    ("office", "study"),
    ("scriptorium", "study"),
    ("stor", "store"),
    ("cellar", "store"),
    ("pantry", "store"),
    ("larder", "store"),
    ("shed", "store"),
    ("barn", "store"),
    ("guard", "guard"),
    ("gate", "guard"),
    ("tower", "guard"),
    ("watch", "guard"),
    ("armo", "guard"),
    ("work", "workshop"),
    ("smith", "workshop"),
    ("forge", "workshop"),
    ("craft", "workshop"),
    ("camp", "camp"),
];
/// What a name says about a room, in small letters.
fn meaning(low: &str) -> Option<&'static str> {
    // `Bar` is one, `Barracks` is none.
    let hit = NAMES.iter().find(|(key, _)| {
        if key.len() < 4 && *key != "bed" {
            low.trim_end_matches(|c: char| c.is_ascii_digit()) == *key
        } else {
            low.contains(key)
        }
    });
    hit.map(|(_, kind)| *kind)
}
/// Whether a name says anything about a room.
pub(super) fn named(low: &str) -> bool {
    meaning(low).is_some() || low.contains("dining")
}

/// Choose a kind for rooms that ask for `auto`: by name, then by size.
pub(super) fn guess(wishes: &mut [Wish]) {
    let area = |w: &Wish| w.floor.size[0] * w.floor.size[1];
    let mut order: Vec<_> = (0..wishes.len())
        .filter(|i| wishes[*i].kind == "auto")
        .collect();
    order.sort_by(|a, b| {
        area(&wishes[*b])
            .total_cmp(&area(&wishes[*a]))
            .then(a.cmp(b))
    });
    // What a house needs, from its largest room on.
    let usual = ["dining", "bedroom", "kitchen", "study", "store", "guard"];
    let taken = |wishes: &[Wish], kind: &str| wishes.iter().any(|w| w.kind == kind);
    let mut turn = 0;
    for i in &order {
        let low = wishes[*i].name.to_ascii_lowercase();
        if wishes[*i].floor.passage {
            wishes[*i].kind = "passage";
        } else if let Some(kind) = meaning(&low) {
            wishes[*i].kind = kind;
        } else if low.contains("hall") || low.contains("dining") || low.contains("mess") {
            wishes[*i].kind = "dining";
        }
    }
    for i in order {
        if wishes[i].kind != "auto" {
            continue;
        }
        if area(&wishes[i]) < 14. {
            wishes[i].kind = "store";
            continue;
        }
        let next = usual.iter().find(|k| !taken(wishes, k)).copied();
        wishes[i].kind = next.unwrap_or_else(|| {
            turn += 1;
            ["bedroom", "store", "study"][turn % 3]
        });
    }
}

/// How much higher each plate of a pile lies.
const PLATE: f64 = 0.019;

/// What lies on a table.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Laid {
    Meal,
    Drinks,
    Work,
    Craft,
    Books,
}

impl Den<'_> {
    pub(super) fn furnish(&mut self, kind: &str) {
        if self.base == "station" {
            return self.deck(kind);
        }
        self.shelves = goods::Hold::of(kind);
        match kind {
            "tavern" => self.tavern(),
            "kitchen" => self.kitchen(),
            "bedroom" => self.bedroom(),
            "dormitory" => self.dormitory(),
            "dining" => self.dining(),
            "study" => self.study(false),
            "library" => self.study(true),
            "store" => self.store(),
            "treasury" => self.treasury(),
            "crypt" => self.crypt(),
            "shrine" => self.shrine(),
            "cells" => self.cells(),
            "throne" => self.throne(),
            "guard" => self.guard(),
            "workshop" => self.workshop(),
            "bath" => self.bath(),
            "camp" => self.camp(),
            "passage" => self.passage(),
            _ => self.empty(),
        }
    }
    pub(super) fn sway(&mut self, most: f64) -> f64 {
        self.rng.between(-most, most)
    }
    /// Steps of a quarter turn for things that belong to the walls.
    fn square(&mut self) -> [f64; 4] {
        [0., 90., 180., 270.].map(|a| a + self.rng.between(-3., 3.))
    }
    pub(super) fn loose(&mut self) -> Vec<f64> {
        (0..6)
            .map(|i| 30. * i as f64 + self.rng.between(-15., 15.))
            .collect()
    }

    /// Tables in a row with seats around them.
    pub(super) fn tables(&mut self, n: usize, seats: &'static str, laid: Laid) -> Group {
        let mut g = Group::default();
        // Oval tables do not join to a long one.
        let n = if self.base == "elven" { 1 } else { n };
        let mut tables = vec![];
        for k in 0..n {
            let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.8;
            tables.push((g.put("table", [x, 0.], 0.), x));
        }
        for &(i, x) in &tables {
            for side in [-1., 1.] {
                let back = if side < 0. { 180. } else { 0. };
                if seats == "bench" {
                    let y = side * (0.67 + self.rng.between(0., 0.12));
                    let at = [x + self.sway(0.06), y];
                    let yaw = back + self.sway(2.5);
                    g.seat("bench", at, yaw);
                    for u in [-0.42, 0.42] {
                        self.cover(&mut g, i, [u, side], laid);
                    }
                    continue;
                }
                for u in [-0.45, 0.45] {
                    if self.chance(0.1) {
                        continue;
                    }
                    let deep = goods::find(seats).unwrap().size[1];
                    // A few stand as if someone just got up.
                    let out = if self.chance(0.2) {
                        self.rng.between(0.12, 0.3)
                    } else {
                        self.rng.between(-0.05, 0.08)
                    };
                    let at = [x + u + self.sway(0.05), side * (0.45 + 0.5 * deep + out)];
                    let yaw = back + self.sway(if out > 0.1 { 24. } else { 7. });
                    g.seat(seats, at, yaw);
                    self.cover(&mut g, i, [u, side], laid);
                }
            }
            self.lay(&mut g, i, laid);
        }
        if seats == "chair" && laid == Laid::Meal && self.base != "elven" {
            for side in [-1., 1.] {
                if self.chance(0.7) {
                    let x = side * (0.9 * n as f64 + 0.28 + self.rng.between(0., 0.1));
                    let yaw = -90. * side + self.sway(8.);
                    g.seat("chair", [x, 0.], yaw);
                    let i = tables[if side < 0. { 0 } else { n - 1 }].0;
                    self.top(&mut g, i, "plate", [side * 0.72, 0.], 0.);
                }
            }
        }
        g
    }
    /// The place of one guest.
    fn cover(&mut self, g: &mut Group, i: usize, [u, side]: [f64; 2], laid: Laid) {
        let (a, b) = (self.sway(0.03), self.sway(0.02));
        match laid {
            Laid::Meal => {
                self.top(g, i, "plate", [u + a, side * 0.29], 0.);
                let yaw = self.rng.between(0., 360.);
                self.top(g, i, "cup", [u + side * 0.17, side * 0.17 + b], yaw);
            }
            Laid::Drinks => {
                if self.chance(0.75) {
                    let yaw = self.rng.between(0., 360.);
                    self.top(g, i, "cup", [u + 2. * a, side * 0.27 + b], yaw);
                }
                if self.chance(0.3) {
                    self.top(g, i, "plate", [u + side * 0.2, side * 0.27], 0.);
                }
            }
            _ => {}
        }
    }
    /// What all share, in the middle of a table.
    fn lay(&mut self, g: &mut Group, i: usize, laid: Laid) {
        let list: &[&'static str] = match laid {
            Laid::Meal => &["candle", "bowl", "jug"],
            Laid::Drinks => &["candle", "jug", "bowl"],
            Laid::Work => &["bowl", "jug", "candle", "bowl", "plate", "cup", "bowl"],
            Laid::Craft => &["candle", "book", "jug"],
            Laid::Books => &["book", "candle", "book"],
        };
        let flip = if self.chance(0.5) { -1. } else { 1. };
        let n = list.len();
        for (k, thing) in list.iter().enumerate() {
            if k > 0 && self.chance(0.25) {
                continue;
            }
            let x = flip * [0., 0.4, -0.38, 0.68, -0.7, 0.2, -0.18][k.min(n - 1)] + self.sway(0.05);
            let y = [0., 0., 0., 0., 0.12, -0.25, 0.27][k];
            let at = [x, y + self.sway(0.05)];
            let yaw = self.rng.between(0., 360.);
            self.top(g, i, thing, at, yaw);
        }
    }
    /// A small table with two or three stools.
    pub(super) fn round(&mut self, seats: &'static str) -> Group {
        let mut g = Group::default();
        let i = g.put("stand", [0.; 2], 0.);
        let n = if self.chance(0.5) { 2 } else { 3 };
        let from = self.rng.between(0., 360.);
        for k in 0..n {
            let a = from + 360. * k as f64 / n as f64 + self.sway(12.);
            let (s, c) = libm::sincos(a.to_radians());
            let r = self.rng.between(0.58, 0.7) + if seats == "chair" { 0.08 } else { 0. };
            g.seat(seats, [r * c, r * s], a - 90. + self.sway(10.));
            self.top(&mut g, i, "cup", [0.15 * c, 0.15 * s], 2. * a);
        }
        self.top(&mut g, i, "candle", [0.; 2], 0.);
        g
    }
    /// Barrels, crates and sacks that were put down beside each other.
    pub(super) fn heap(&mut self, width: f64, deep: bool, what: &[&'static str]) -> Group {
        let mut g = Group::default();
        let mut front = 0f64;
        for row in 0..if deep { 2 } else { 1 } {
            let mut x = -0.5 * width;
            let y0 = front;
            if row == 1 {
                x += self.rng.between(0., 0.4 * width);
            }
            loop {
                let k = (self.rng.unit() * what.len() as f64) as usize;
                let thing = what[k];
                let [w, d, h] = goods::find(thing).unwrap().size;
                let yaw = match thing {
                    "crate" => self.sway(9.),
                    "chest" => self.sway(3.),
                    _ => self.rng.between(0., 360.),
                };
                let (s, c) = libm::sincos(yaw.to_radians());
                let (s, c) = (s.abs(), c.abs());
                let [a, b] = [w * c + d * s, w * s + d * c];
                if x + a > 0.5 * width + 0.02 || row == 1 && self.chance(0.35) {
                    break;
                }
                let y = y0 - 0.5 * b - 0.02 - self.rng.between(0., 0.05);
                front = front.min(y - 0.5 * b);
                let i = g.put(thing, [x + 0.5 * a, y], yaw);
                if thing == "crate" && self.chance(0.4) && self.floor.size[2] > 2.6 {
                    // A second one on top, or something small.
                    if self.chance(0.65) && !self.floor.snap {
                        let mut up = g.items[i].clone();
                        up.at[2] = self.tops.peak("crate").unwrap_or(h);
                        up.yaw += self.sway(16.);
                        up.base = false;
                        g.items.push(up);
                    } else {
                        let small = if self.chance(0.5) { "jug" } else { "bowl" };
                        self.top(&mut g, i, small, [0.; 2], 40.);
                    }
                }
                x += a + self.rng.between(0.015, 0.09);
            }
        }
        g
    }
    pub(super) fn stores(&mut self, n: usize, what: &[&'static str], spot: Spot) {
        for _ in 0..n {
            for wide in [2.2, 1.5, 0.8] {
                let width = wide + self.sway(0.2);
                let deep = wide > 1. && self.chance(0.6);
                let g = self.heap(width, deep, what);
                if !g.items.is_empty() && self.wall(width, &g, spot) {
                    break;
                }
            }
        }
    }
    /// One piece at a wall with something on it.
    pub(super) fn piece(&mut self, thing: &'static str, on: &[&'static str], spot: Spot) -> bool {
        let mut g = Group::default();
        let [w, d, _] = goods::find(thing).unwrap().size;
        let i = g.put(thing, [0., -0.5 * d - 0.01], 0.);
        if thing == "bench" {
            g.items[i].seat = true;
        }
        g.used(i);
        let n = on.len();
        for (k, small) in on.iter().enumerate() {
            let x = (k as f64 + 0.5) / n as f64 - 0.5;
            let at = [0.8 * w * x + self.sway(0.05), self.sway(0.07)];
            let yaw = self.rng.between(-40., 40.);
            self.top(&mut g, i, small, at, yaw);
        }
        self.wall(w, &g, spot)
    }
    /// A fire with chairs before it.
    pub(super) fn hearth(&mut self, cosy: bool, spot: Spot) -> bool {
        let warm = matches!(self.base, "station");
        let mut g = Group::default();
        let d = goods::find("stove").unwrap().size[1];
        let i = g.put("stove", [0., -0.5 * d - 0.01], 0.);
        g.used(i);
        if cosy && !warm {
            let mut full = g.clone();
            full.rug("rug", [0., -2.5], 90. + self.sway(4.));
            for side in [-1., 1.] {
                let at = [side * self.rng.between(0.85, 1.05), -2.45 + self.sway(0.15)];
                let yaw = 180. + side * 24. + self.sway(9.);
                full.seat("chair", at, yaw);
            }
            let i = full.put("stand", [0.02, -2.75], self.sway(20.));
            self.top(&mut full, i, "cup", [0.12, 0.06], 30.);
            self.top(&mut full, i, "book", [-0.08, 0.], 20.);
            if self.wall(2.8, &full, spot) {
                return true;
            }
        }
        self.wall(1.6, &g, spot)
    }
    /// A run of counters along the wall, as in a kitchen.
    pub(super) fn sideboard(&mut self, n: usize, on: &[&'static str], spot: Spot) -> bool {
        for n in (1..=n).rev() {
            let mut g = Group::default();
            for k in 0..n {
                let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.61;
                let i = g.put("counter", [x, -0.36], 0.);
                g.used(i);
                for u in [-0.55, -0.18, 0.2, 0.56] {
                    if self.chance(0.85) {
                        let pick = (self.rng.unit() * on.len() as f64) as usize;
                        let at = [u + self.sway(0.06), self.sway(0.12)];
                        let yaw = self.rng.between(0., 360.);
                        self.top(&mut g, i, on[pick], at, yaw);
                    }
                }
            }
            if self.wall(1.61 * n as f64, &g, spot) {
                return true;
            }
        }
        false
    }

    /// Shelves behind a counter and stools before it.
    fn bar(&mut self) -> bool {
        let long = if self.area() > 60. { 3 } else { 2 };
        for n in (1..=long).rev() {
            let mut g = Group::default();
            let width = 1.61 * n as f64;
            for k in 0..n {
                let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.61;
                let i = g.put("counter", [x, -1.9], 0.);
                for u in [-0.5, 0.05, 0.5] {
                    let small = ["cup", "jug", "cup", "candle", "bowl"];
                    let pick = (self.rng.unit() * small.len() as f64) as usize;
                    let (at, yaw) = ([u + self.sway(0.1), 0.1 + self.sway(0.08)], self.sway(180.));
                    self.top(&mut g, i, small[pick], at, yaw);
                }
                for u in [-0.4, 0.4] {
                    if self.chance(0.8) {
                        let at = [x + u + self.sway(0.08), -2.52 - self.rng.between(0., 0.12)];
                        g.seat("stool", at, self.sway(40.));
                    }
                }
                if k % 2 == 0 {
                    g.put("shelf", [x, -0.21], 0.);
                } else {
                    for u in [-0.4, 0.36] {
                        g.put("barrel", [x + u, -0.36], self.rng.between(0., 360.));
                    }
                }
            }
            // The landlord stands behind it.
            g.marks.push(([0., -1.1], 0.45));
            if self.wall(width, &g, Spot::Far) {
                return true;
            }
        }
        false
    }
    fn tavern(&mut self) {
        self.must(Self::bar);
        if self.area() > 34. {
            self.hearth(false, Spot::Spread);
        }
        let n = self.many(9.5).clamp(1, 26);
        let mut misses = 0;
        for k in 0..n {
            let g = match (self.rng.unit() * 4.) as usize {
                _ if k == 0 && self.area() > 70. => self.tables(2, "bench", Laid::Drinks),
                0 => self.tables(1, "bench", Laid::Drinks),
                1 => self.tables(1, "chair", Laid::Drinks),
                2 => self.tables(1, "stool", Laid::Drinks),
                _ => self.round("stool"),
            };
            let yaws = if self.chance(0.7) {
                self.square().to_vec()
            } else {
                self.loose()
            };
            if !self.open(&g, &yaws, Spot::Spread) {
                let small = self.round("stool");
                let yaws = self.loose();
                misses += usize::from(!self.open(&small, &yaws, Spot::Spread));
                if misses > 2 {
                    break;
                }
            }
        }
        let n = self.many(45.).clamp(1, 6);
        self.stores(n, &["barrel", "barrel", "crate", "sack"], Spot::Corner);
        if self.area() > 50. {
            self.piece("bench", &[], Spot::Any);
        }
    }
    /// The fire with the counters beside it, the table of the cook before both,
    /// and the food together in its own corner.
    fn kitchen(&mut self) {
        let area = self.area();
        self.must(|den| den.hearth(false, Spot::Far));
        let near = self.groups.first().map_or(Spot::Any, |p| Spot::Near(*p));
        let n = 1 + usize::from(area > 26.) + usize::from(area > 80.);
        if !self.dresser(n, near) {
            self.dresser(1, Spot::Any);
        }
        self.cook();
        // Pans hang above the counters before a shelf takes the wall.
        let pans = self.many(14.).clamp(2, 6);
        self.hang(pans / 2, true);
        // Large ones have an oven as well, with a table of its own.
        let oven = area > 80. && self.hearth(false, Spot::Spread);
        // Food stands together, later ones beside the first.
        let mut spot = Spot::Corner;
        for _ in 0..self.many(34.).clamp(1, 4) {
            if self.larder(spot) {
                spot = self.groups.last().map_or(spot, |p| Spot::Near(*p));
            }
        }
        for k in 1..self.many(30.).clamp(1, 5) {
            // Those who work here eat here as well.
            let g = if k == 2 {
                self.tables(1, "bench", Laid::Meal)
            } else {
                self.workplace(true)
            };
            let yaws = self.square();
            let near = self.fireside().filter(|_| oven && k == 1);
            if near.is_some_and(|p| self.open(&g, &yaws, Spot::Near(p))) {
                continue;
            }
            if !self.open(&g, &yaws, Spot::Spread) {
                break;
            }
        }
        // The long walls that are still empty.
        for k in 0..self.many(22.).min(6) {
            match k % 4 {
                0 => self.ledge(Spot::Spread),
                1 => self.dresser(1 + usize::from(area > 50.), Spot::Spread),
                2 => self.piece("shelf", &[], Spot::Spread),
                _ => self.piece("wardrobe", &[], Spot::Spread),
            };
        }
        for k in 0..self.many(18.).min(6) {
            match k % 3 {
                0 => self.piece("bench", &[], Spot::Spread),
                1 => self.piece("stand", &["jug"], Spot::Spread),
                _ => self.piece("chest", &["bowl"], Spot::Spread),
            };
        }
        self.hang(pans - pans / 2, false);
    }
    /// The main table of a kitchen, near the fire if the ways allow it.
    fn cook(&mut self) {
        let g = self.workplace(false);
        let yaws = self.square();
        let near = self.fireside().map_or(Spot::Middle, Spot::Near);
        if self.open(&g, &yaws, near) || self.open(&g, &yaws, Spot::Middle) {
            return;
        }
        // A narrow kitchen has it at the wall.
        if !self.ledge(Spot::Any) {
            self.piece("stand", &["jug"], Spot::Any);
        }
    }
    /// A table at the wall. Unlike a counter it also fits below a window.
    fn ledge(&mut self, spot: Spot) -> bool {
        let mut g = Group::default();
        let i = g.put("table", [0., -0.46], 0.);
        g.used(i);
        self.spread(&mut g, i, 4);
        self.wall(1.8, &g, spot)
    }
    /// The floor before the last fire.
    fn fireside(&self) -> Option<[f64; 2]> {
        let fire = self.items.iter().rfind(|i| i.thing == "stove")?;
        let [x, y] = turned(fire.yaw, [0., -2.1]);
        Some([fire.at[0] + x, fire.at[1] + y])
    }
    /// A table to work at. Cooks stand, one stool is enough.
    fn workplace(&mut self, stock: bool) -> Group {
        let mut g = Group::default();
        let i = g.put("table", [0.; 2], 0.);
        self.spread(&mut g, i, 4);
        let side = if self.chance(0.5) { 1. } else { -1. };
        let at = [0.45 * side + self.sway(0.1), side * (0.7 + self.sway(0.05))];
        let yaw = self.sway(20.);
        g.seat("stool", at, yaw);
        if stock {
            // Flour or water within reach.
            let kind = (self.rng.unit() * 4.) as usize;
            let yaw = self.sway(12.);
            match kind {
                0 if self.base != "industrial" => {
                    g.put("barrel", [-side * 1.3, self.sway(0.08)], yaw);
                }
                1 => {
                    let i = g.put("crate", [-side * 1.34, self.sway(0.06)], yaw);
                    self.top(&mut g, i, "bowl", [0.; 2], 40.);
                }
                _ => {
                    for y in [-0.24, 0.27] {
                        let at = [-side * 1.22, y + self.sway(0.02)];
                        g.put("sack", at, self.sway(9.));
                    }
                }
            }
        }
        g.marks = vec![([0., -0.95], 0.4), ([0., 0.95], 0.4)];
        g
    }
    /// Work in progress in `n` places along a table or counter.
    fn spread(&mut self, g: &mut Group, i: usize, n: usize) {
        let [w, d, _] = goods::find(g.items[i].thing).unwrap().size;
        let from = (self.rng.unit() * 5.) as usize;
        for k in 0..n {
            let x = ((k as f64 + 0.5) / n as f64 - 0.5) * (w - 0.1) + self.sway(0.03);
            let y = self.sway(0.5 * d - 0.27);
            let flip = if self.chance(0.5) { 1. } else { -1. };
            let yaw = self.rng.between(0., 360.);
            match (from + k) % 5 {
                0 => self.pile(g, i, [x, y]),
                1 => {
                    self.top(g, i, "jug", [x, y], yaw);
                    for (u, v) in [(0.14, 0.13), (-0.07, 0.18), (0.19, -0.03)] {
                        if self.chance(0.8) {
                            let yaw = self.rng.between(0., 360.);
                            self.top(g, i, "cup", [x + flip * u, y - v * y.signum()], yaw);
                        }
                    }
                }
                2 => {
                    self.top(g, i, "candle", [x, y], yaw);
                    self.top(g, i, "plate", [x + 0.05, y - 0.22 * y.signum()], 0.);
                }
                _ => {
                    // Bread and fruit, one bowl behind the other.
                    self.top(g, i, "bowl", [x, 0.15 * flip], yaw);
                    if self.chance(0.6) {
                        let at = [x + self.sway(0.05), -0.15 * flip];
                        self.top(g, i, "bowl", at, yaw + 70.);
                    }
                }
            }
        }
    }
    /// Plates in each other.
    fn pile(&mut self, g: &mut Group, i: usize, at: [f64; 2]) {
        let n = g.items.len();
        self.top(g, i, "plate", at, 0.);
        if g.items.len() > n && !self.floor.snap {
            for k in 1..3 + (self.rng.unit() * 4.) as usize {
                let mut next = g.items[n].clone();
                next.at[2] += PLATE * k as f64;
                g.items.push(next);
            }
        }
    }
    /// Counters in a row with crockery and food on them.
    fn dresser(&mut self, n: usize, spot: Spot) -> bool {
        (1..=n).rev().any(|n| {
            let mut g = Group::default();
            for k in 0..n {
                let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.61;
                let i = g.put("counter", [x, -0.36], 0.);
                g.used(i);
                self.spread(&mut g, i, 3);
            }
            self.wall(1.61 * n as f64, &g, spot)
        })
    }
    /// A shelf with food between barrels, crates and sacks.
    fn larder(&mut self, spot: Spot) -> bool {
        let rows: [&[&'static str]; 5] = [
            &["sack", "barrel", "shelf", "crate", "sack", "sack"],
            &["barrel", "shelf", "sack", "sack"],
            &["shelf", "sack", "sack"],
            &["shelf"],
            &["barrel", "sack", "sack"],
        ];
        let flip = self.chance(0.5);
        for row in rows {
            let mut g = Group::default();
            let mut x = 0.;
            for &thing in row {
                // Its barrels are drums of oil.
                let oil = thing == "barrel" && self.base == "industrial";
                let thing = if oil { "crate" } else { thing };
                let [w, d, _] = goods::find(thing).unwrap().size;
                let yaw = match thing {
                    "shelf" => 0.,
                    "barrel" => self.rng.between(0., 360.),
                    _ => self.sway(9.),
                };
                let (s, c) = libm::sincos(yaw.to_radians());
                let [a, b] = [w * c.abs() + d * s.abs(), w * s.abs() + d * c.abs()];
                let i = g.put(thing, [x + 0.5 * a, -0.5 * b - 0.01], yaw);
                match thing {
                    "shelf" => g.used(i),
                    "crate" => self.top(&mut g, i, "bowl", [0.; 2], 40.),
                    _ => {}
                }
                x += a + self.rng.between(0.02, 0.06);
            }
            for i in &mut g.items {
                i.at[0] -= 0.5 * x;
                if flip {
                    i.at[0] = -i.at[0];
                }
            }
            for (p, _) in &mut g.marks {
                p[0] -= 0.5 * x;
                if flip {
                    p[0] = -p[0];
                }
            }
            if self.wall(x, &g, spot) {
                if row.len() == 1 {
                    // No room beside it, but close by.
                    let near = self.groups.last().map_or(spot, |p| Spot::Near(*p));
                    self.stores(1, &["sack", "sack", "crate"], near);
                }
                return true;
            }
        }
        false
    }
    /// A bed with its head at the wall and what stands around it.
    pub(super) fn bed(&mut self, full: bool) -> Group {
        let mut g = Group::default();
        let i = g.put("bed", [0., -1.06], 0.);
        g.items[i].seat = true;
        let side = if self.chance(0.5) { 1. } else { -1. };
        // Someone gets in from one of the long sides.
        g.marks.push(([side * 1., -1.3], 0.45));
        if full {
            let i = g.put("stand", [-side * 0.84, -0.27], 0.);
            self.top(&mut g, i, "candle", [0.08, 0.05], 0.);
            self.top(&mut g, i, "book", [-0.1, -0.08], 25.);
            if self.chance(0.7) {
                let at = [self.sway(0.05), -2.45];
                g.put("chest", at, self.sway(2.));
            }
            g.rug("rug", [side * 0.75, -1.7], self.sway(4.));
        }
        g
    }
    fn bedroom(&mut self) {
        let n = self.many(26.).clamp(1, 3);
        for k in 0..n {
            let g = self.bed(true);
            let spot = if k == 0 { Spot::Far } else { Spot::Spread };
            if !self.wall(2.2, &g, spot) {
                let g = self.bed(false);
                if !self.wall(1.15, &g, spot) {
                    break;
                }
            }
        }
        for k in 0..self.many(24.).clamp(1, 3) {
            self.piece(
                "wardrobe",
                &[],
                if k == 0 { Spot::Spread } else { Spot::Any },
            );
        }
        if self.area() > 22. {
            self.hearth(self.area() > 34., Spot::Spread);
        }
        self.desk(Spot::Any);
        for _ in 0..self.many(30.).min(4) {
            let thing = if self.chance(0.6) { "chest" } else { "shelf" };
            self.piece(thing, &[], Spot::Any);
        }
        if self.area() > 40. {
            let g = self.round("chair");
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
    }
    fn dormitory(&mut self) {
        let n = self.many(7.).clamp(2, 24);
        let mut done = 0;
        // Rows along the longer walls.
        let first = usize::from(self.half[1] > self.half[0]);
        for turn in 0..2 * n {
            if done >= n {
                break;
            }
            let mut g = Group::default();
            let i = g.put("bed", [-0.45, -1.06], 0.);
            g.items[i].seat = true;
            // Room to get in between two beds.
            g.marks.push(([0.56, -1.4], 0.35));
            let small = if self.chance(0.6) { "stand" } else { "chest" };
            let wide = if small == "stand" {
                let i = g.put("stand", [0.44, -0.27], self.sway(3.));
                let top = if self.chance(0.4) { "candle" } else { "cup" };
                self.top(&mut g, i, top, [0.05, 0.], 0.);
                2.
            } else {
                g.put("chest", [-0.45 + self.sway(0.04), -2.45], self.sway(3.));
                2.
            };
            let side = first + 2 * (turn % 2);
            let placed = self.wall(wide, &g, Spot::Side(side));
            done += usize::from(placed);
            if !placed && turn > 3 && !self.wall(wide, &g, Spot::Any) {
                break;
            }
        }
        self.hearth(false, Spot::Spread);
        for _ in 0..self.many(60.).clamp(1, 3) {
            let g = if self.chance(0.5) {
                self.tables(1, "bench", Laid::Drinks)
            } else {
                self.round("stool")
            };
            let yaws = self.square();
            self.open(&g, &yaws, Spot::Middle);
        }
        for _ in 0..self.many(30.).clamp(1, 4) {
            let thing = if self.chance(0.5) {
                "wardrobe"
            } else {
                "shelf"
            };
            self.piece(thing, &[], Spot::Any);
        }
    }
    fn dining(&mut self) {
        let [a, b] = self.half;
        // As long as the room, in one or more rows.
        let long = ((2. * a.max(b) - 4.) / 1.8).floor().clamp(1., 5.) as usize;
        let yaw = if a > b { 0. } else { 90. };
        let rows = self.many(42.).clamp(1, 8);
        let mut spot = Spot::Middle;
        for _ in 0..rows {
            let mut done = false;
            for n in (1..=long).rev() {
                let seats = if n > 2 || self.chance(0.3) {
                    "bench"
                } else {
                    "chair"
                };
                let mut g = self.tables(n, seats, Laid::Meal);
                if n <= 2 && self.chance(0.7) {
                    g.rug("rug", [0.; 2], 90.);
                }
                if self.open(&g, &[yaw], spot) {
                    done = true;
                    break;
                }
            }
            if !done {
                break;
            }
            spot = Spot::Spread;
        }
        self.hearth(self.area() > 60., Spot::Far);
        self.sideboard(1, &["plate", "bowl", "jug", "candle", "cup"], Spot::Spread);
        for _ in 0..self.many(40.).clamp(1, 5) {
            let k = (self.rng.unit() * 3.) as usize;
            let on: &[&'static str] = if k == 0 { &["candle", "jug"] } else { &[] };
            self.piece(["chest", "shelf", "bench"][k], on, Spot::Any);
        }
        if self.area() > 60. {
            self.stores(1, &["barrel", "barrel", "crate"], Spot::Corner);
        }
    }
    /// A place to write with its chair.
    fn desk(&mut self, spot: Spot) -> bool {
        let mut g = Group::default();
        let i = g.put("desk", [0., -0.36], 0.);
        for (small, at, yaw) in [
            ("candle", [-0.5, 0.18], 0.),
            ("book", [0.42, 0.12], 12.),
            ("cup", [-0.28, 0.2], 200.),
            ("book", [0.02, 0.16], -70.),
        ] {
            if small != "cup" || self.chance(0.6) {
                let (p, turn) = ([at[0] + self.sway(0.04), at[1]], self.sway(20.));
                self.top(&mut g, i, small, p, yaw + turn);
            }
        }
        let out = self.rng.between(0., 0.22);
        let at = [-0.14 + self.sway(0.06), -1. - out];
        g.seat("chair", at, 180. + self.sway(8. + 80. * out));
        self.wall(1.4, &g, spot)
    }
    fn study(&mut self, large: bool) {
        self.desk(Spot::Far);
        for _ in 0..self
            .many(if large { 60. } else { 40. })
            .clamp(usize::from(self.area() > 24.), 6)
        {
            let mut g = self.tables(1, "chair", Laid::Books);
            g.rug("rug", [0.; 2], 90.);
            let yaws = self.square();
            if !self.open(&g, &yaws, Spot::Spread) {
                break;
            }
        }
        if large && 2. * self.half[0].min(self.half[1]) > 7. {
            // Shelves back to back form alleys.
            let deep = 2. * self.half[0].min(self.half[1]);
            let n = ((deep - 4.4) / 1.21).floor().clamp(1., 4.) as usize;
            let yaw = if self.half[0] > self.half[1] { 90. } else { 0. };
            let mut g = Group::default();
            for k in 0..n {
                let x = (k as f64 - 0.5 * (n - 1) as f64) * 1.21;
                for (y, yaw) in [(-0.21, 0.), (0.21, 180.)] {
                    let i = g.put("shelf", [x, y], yaw);
                    g.used(i);
                }
            }
            for _ in 0..self.many(34.).clamp(1, 10) {
                if !self.open(&g, &[yaw], Spot::Spread) {
                    break;
                }
            }
        }
        if large && !self.items.iter().any(|i| i.thing == "shelf") {
            self.must(|den| den.piece("shelf", &[], Spot::Row));
        }
        for _ in 0..self.many(if large { 6. } else { 11. }).clamp(2, 24) {
            if !self.piece("shelf", &[], Spot::Row) {
                break;
            }
        }
        let mut g = Group::default();
        let i = g.put("lectern", [0.; 2], 0.);
        g.used(i);
        let yaws = self.loose();
        self.open(&g, &yaws, Spot::Spread);
        if self.area() > 26. {
            self.hearth(true, Spot::Spread);
        }
        self.piece("chest", &[], Spot::Corner);
        if self.chance(0.6) {
            self.piece("stand", &["candle"], Spot::Any);
        }
    }
    fn store(&mut self) {
        for _ in 0..self.many(15.).clamp(1, 12) {
            if !self.piece("shelf", &[], Spot::Row) {
                break;
            }
        }
        let all = ["crate", "barrel", "sack", "crate", "barrel", "chest"];
        let n = self.many(7.).clamp(2, 24);
        self.stores(n, &all, Spot::Spread);
        // Goods also stand in the middle of a large one.
        for _ in 0..self.many(24.).clamp(usize::from(self.area() > 20.), 12) {
            let mut g = self.heap(2., true, &["crate", "crate", "barrel", "sack"]);
            let mut back = self.heap(2., false, &["crate", "barrel"]);
            for i in &mut back.items {
                i.at[1] = -i.at[1] + 0.03;
            }
            g.items.append(&mut back.items);
            let yaws = self.square();
            if !self.open(&g, &yaws, Spot::Spread) {
                break;
            }
        }
        self.piece("table", &["book", "candle", "jug"], Spot::Any);
    }
    fn treasury(&mut self) {
        for k in 0..self.many(32.).clamp(1, 8) {
            let mut g = Group::default();
            g.put("hoard", [0.; 2], 0.);
            if self.chance(0.6) {
                let a = self.rng.between(0., 360.);
                let p = turned(a, [0., -1.3]);
                g.put("chest", p, a + self.sway(14.));
            }
            let yaws = self.loose();
            let spot = if k == 0 { Spot::Middle } else { Spot::Spread };
            if !self.open(&g, &yaws, spot) {
                break;
            }
        }
        for _ in 0..self.many(9.).clamp(2, 16) {
            if !self.piece("chest", &[], Spot::Spread) {
                break;
            }
        }
        for _ in 0..self.many(26.).clamp(1, 6) {
            let mut g = Group::default();
            g.put("hoard", [0., -0.66], 0.);
            self.wall(1.5, &g, Spot::Corner);
        }
        for _ in 0..self.many(30.).clamp(1, 5) {
            self.piece("rack", &[], Spot::Any);
            self.piece("stand", &["candle", "cup"], Spot::Any);
        }
        self.piece("shelf", &[], Spot::Any);
        let mut g = Group::default();
        let i = g.put("lectern", [0.; 2], 0.);
        g.used(i);
        let yaws = self.square();
        self.open(&g, &yaws, Spot::Spread);
    }
    /// Fire bowls while the scene has lamps for them.
    fn bowls(&mut self, n: usize, spot: Spot) {
        for _ in 0..n {
            if self.flames == 0 {
                return;
            }
            let mut g = Group::default();
            g.put("brazier", [0., -0.4], 0.);
            if !self.wall(0.8, &g, spot) {
                return;
            }
        }
    }
    pub(super) fn crypt(&mut self) {
        // One coffin for the lord of the place, the others along the walls.
        if self.area() > 34. {
            let mut g = Group::default();
            g.put("sarcophagus", [0.; 2], 0.);
            let yaws = self.square();
            self.open(&g, &yaws, Spot::Middle);
        }
        self.bowls(1, Spot::Far);
        // A large tomb has rows in the open too.
        for _ in 0..(self.area() / 45.) as usize {
            let mut g = Group::default();
            g.put("sarcophagus", [0.; 2], 0.);
            let yaws = self.square();
            self.open(&g, &yaws, Spot::Spread);
        }
        for _ in 0..self.many(11.).clamp(1, 12) {
            let mut g = Group::default();
            g.put("sarcophagus", [0., -1.17], 0.);
            if !self.wall(1.5, &g, Spot::Row) {
                break;
            }
        }
        let n = self.many(45.).clamp(1, 3);
        self.bowls(n, Spot::Corner);
        for _ in 0..self.many(30.).clamp(1, 4) {
            self.piece("stand", &["candle"], Spot::Spread);
        }
    }
    pub(super) fn shrine(&mut self) {
        let mut g = Group::default();
        let i = g.put("altar", [0., -0.75], 0.);
        for x in [-0.62, 0.62] {
            self.top(&mut g, i, "candle", [x, 0.05], 0.);
        }
        self.top(&mut g, i, "bowl", [0., 0.05], 0.);
        g.marks.push(([0., -1.75], 0.4));
        if self.floor.size[1].min(self.floor.size[0]) > 4.5 {
            g.rug("rug", [0., -2.3], 90.);
        }
        let entry = self.entry();
        let far = entry.map_or(2, |d| (d.side + 2) % 4);
        self.must(|den| {
            [Spot::Side(far), Spot::Far, Spot::Any]
                .into_iter()
                .any(|spot| den.wall(1.9, &g, spot))
        });
        let n = self.many(28.).clamp(1, 4);
        self.bowls(n, Spot::Corner);
        for _ in 0..self.many(16.).clamp(1, 8) {
            if !self.piece("bench", &[], Spot::Row) {
                break;
            }
        }
        self.piece("lectern", &[], Spot::Any);
        self.piece("stand", &["jug", "bowl"], Spot::Any);
        self.piece("chest", &[], Spot::Corner);
    }
    pub(super) fn cells(&mut self) {
        let mut free = false;
        for k in 0..self.many(12.).clamp(1, 12) {
            let mut g = Group::default();
            let i = g.put("cage", [0., -1.02], 0.);
            g.used(i);
            let fits = if k == 0 {
                self.wall(2.32, &g, Spot::Far) || self.wall(2.32, &g, Spot::Row)
            } else {
                self.wall(2.32, &g, Spot::Row)
            };
            // Between narrow bays no cage fits, there they stand free.
            free |= k == 0 && !fits;
            let yaws = [0., 90., 180., 270.];
            if !(fits || free && k < 3 && self.open(&g, &yaws, Spot::Any)) {
                break;
            }
        }
        // A place for whoever has the keys.
        let g = self.round("stool");
        let yaws = self.square();
        self.open(&g, &yaws, Spot::Spread);
        self.bowls(1, Spot::Any);
        self.piece("rack", &[], Spot::Any);
        self.piece("bench", &[], Spot::Any);
        let n = self.many(40.).clamp(1, 3);
        self.stores(n, &["barrel", "sack", "crate"], Spot::Corner);
    }
    fn throne(&mut self) {
        let mut g = Group::default();
        let i = g.put("throne", [0., -1.1], 0.);
        g.items[i].seat = true;
        g.marks.push(([0., -2.1], 0.4));
        for x in [-1.15, 1.15] {
            let i = g.put("stand", [x, -1.], 0.);
            self.top(&mut g, i, "candle", [0.; 2], 0.);
        }
        let entry = self.entry();
        let far = entry.map_or(2, |d| (d.side + 2) % 4);
        let mut placed = false;
        for spot in [Spot::Side(far), Spot::Far] {
            if self.wall(2.9, &g, spot) {
                placed = true;
                break;
            }
        }
        if placed {
            // A long carpet from the throne to the door, and room to kneel.
            let item = &self.items[self.items.len() - g.items.len()];
            let (p, yaw) = ([item.at[0], item.at[1]], item.yaw);
            let q = turned(yaw, [0., -2.4]);
            let court = [p[0] + q[0], p[1] + q[1]];
            self.keep.push(Quad::new(court, [2.6, 1.8], yaw, 0.));
            for k in 0..12 {
                let q = turned(yaw, [0., -2.5 - 3.62 * k as f64]);
                let mut r = Group::default();
                r.rug("runner", [p[0] + q[0], p[1] + q[1]], yaw);
                let q = quad(&r.rugs[0]);
                let ends = q.point([0., -q.half[1]]);
                let inside = (0..2).all(|i| ends[i].abs() < self.half[i] - 0.1);
                // It would hang over the hollows of a cave.
                if !inside || self.floor.rough || !self.map.free(&q) {
                    break;
                }
                // Nothing stands on it.
                self.keep.push(Quad { top: 0., ..q });
                self.rugs.push(q);
                self.items.append(&mut r.rugs);
            }
        }
        for _ in 0..self.many(34.).clamp(2, 10) {
            self.piece("rack", &[], Spot::Row);
        }
        for _ in 0..self.many(18.).clamp(2, 16) {
            if !self.piece("bench", &[], Spot::Row) {
                break;
            }
        }
        for _ in 0..self.many(60.).clamp(1, 4) {
            self.piece("chest", &["candle"], Spot::Corner);
        }
        if self.area() > 90. {
            for _ in 0..self.many(110.).clamp(1, 4) {
                let g = self.tables(2, "bench", Laid::Meal);
                let yaws = self.square();
                self.open(&g, &yaws, Spot::Spread);
            }
        }
    }
    fn guard(&mut self) {
        self.must(|den| den.piece("rack", &[], Spot::Spread));
        for _ in 1..self.many(20.).clamp(1, 8) {
            self.piece("rack", &[], Spot::Spread);
        }
        for _ in 0..self.many(34.).clamp(1, 6) {
            let g = if self.chance(0.7) {
                self.tables(1, "stool", Laid::Drinks)
            } else {
                self.round("stool")
            };
            let yaws = self.square();
            if !self.open(&g, &yaws, Spot::Middle) {
                let g = self.round("stool");
                self.open(&g, &yaws, Spot::Middle);
            }
        }
        if self.area() > 16. {
            let g = self.bed(false);
            self.wall(1.15, &g, Spot::Corner);
        }
        if self.area() > 20. {
            self.hearth(false, Spot::Spread);
        }
        self.piece("chest", &[], Spot::Any);
        self.piece("bench", &[], Spot::Any);
        let n = self.many(26.).clamp(1, 4);
        self.stores(n, &["barrel", "crate", "sack"], Spot::Corner);
        if self.area() > 40. {
            self.piece("shelf", &[], Spot::Any);
        }
    }
    fn workshop(&mut self) {
        // The anvil stands within reach of the fire.
        let mut g = Group::default();
        let i = g.put("stove", [0., -0.41], 0.);
        g.used(i);
        g.put("anvil", [self.sway(0.3), -2.05], self.sway(30.));
        g.put("barrel", [1.15, -0.4], self.rng.between(0., 360.));
        if !self.wall(2.9, &g, Spot::Far) {
            self.hearth(false, Spot::Spread);
            let mut g = Group::default();
            g.put("anvil", [0.; 2], 0.);
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
        for k in 0..self.many(17.).clamp(1, 8) {
            let mut g = Group::default();
            let i = g.put("workbench", [0., -0.41], 0.);
            self.top(&mut g, i, "candle", [-0.1, 0.14], 0.);
            if self.chance(0.3) {
                self.top(&mut g, i, "cup", [0.22, 0.1], 0.);
            }
            if self.chance(0.7) {
                let at = [self.sway(0.5), -1.15 - self.rng.between(0., 0.2)];
                g.seat("stool", at, self.sway(60.));
            } else {
                g.used(i);
            }
            let spot = if k == 0 { Spot::Far } else { Spot::Spread };
            if k == 0 {
                self.must(|den| den.wall(1.8, &g, spot));
            } else if !self.wall(1.8, &g, spot) {
                break;
            }
        }
        for _ in 0..self.many(40.).clamp(1, 5) {
            let g = self.tables(1, "stool", Laid::Craft);
            let yaws = self.square();
            self.open(&g, &yaws, Spot::Middle);
        }
        for _ in 0..self.many(24.).clamp(1, 5) {
            self.piece("shelf", &[], Spot::Any);
        }
        let n = self.many(18.).clamp(1, 8);
        self.stores(n, &["crate", "crate", "barrel", "sack"], Spot::Corner);
    }
    pub(super) fn camp(&mut self) {
        // Nobody ties sacks on board of a station.
        let deck = self.base == "station";
        let sack = if deck { "crate" } else { "sack" };
        let mut g = Group::default();
        g.put("campfire", [0.; 2], 0.);
        // Benches on two or three sides of the fire.
        let from = self.rng.between(0., 360.);
        for k in 0..4 {
            if k == 3 || self.chance(0.15) {
                continue;
            }
            let a = from + 90. * k as f64 + self.sway(12.);
            let (s, c) = libm::sincos(a.to_radians());
            let r = self.rng.between(1.45, 1.75);
            let thing = if self.chance(0.65) { "bench" } else { "stool" };
            g.seat(thing, [r * c, r * s], a - 90. + self.sway(6.));
        }
        if !self.open(&g, &[0.], Spot::Middle) {
            g = Group::default();
            g.put("campfire", [0.; 2], 0.);
            self.open(&g, &[0.], Spot::Middle);
        }
        let fire = self.groups.first().copied().unwrap_or_default();
        // Tents around it, open towards the fire.
        let n = self.many(26.).clamp(1, 10);
        let start = self.rng.between(0., 360.);
        let mut done = 0;
        'ring: for ring in 0..4 {
            let r = 4.4 + 4.2 * ring as f64;
            let most = 6 + 5 * ring;
            for k in 0..most {
                if done >= n {
                    break 'ring;
                }
                let a = start + 360. * k as f64 / most as f64 + self.sway(8.);
                let (s, c) = libm::sincos(a.to_radians());
                let r = r + self.rng.between(-0.2, 0.6);
                let mut g = Group::default();
                let i = g.put("tent", [0.; 2], self.sway(8.));
                g.used(i);
                if self.chance(0.6) {
                    let x = if self.chance(0.5) { 2.05 } else { -2.05 };
                    let thing = ["crate", sack, "barrel", "chest"];
                    let pick = (self.rng.unit() * 4.) as usize;
                    g.put(thing[pick], [x, self.sway(1.)], self.sway(20.));
                }
                let g = Self::moved(&g, [fire[0] + r * c, fire[1] + r * s], a - 90.);
                if self.fits(&g) && self.settle(g) {
                    done += 1;
                }
            }
        }
        for _ in 0..self.many(30.).clamp(1, 8) {
            let width = self.rng.between(0.9, 1.9);
            let g = self.heap(width, false, &["crate", "barrel", sack, sack]);
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
        if self.area() > 70. {
            let mut g = self.tables(1, "bench", Laid::Meal);
            if deck {
                deck::bare(&mut g);
            }
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
    }
    fn passage(&mut self) {
        for _ in 0..self.many(16.).min(8) {
            let k = (self.rng.unit() * 5.) as usize;
            match k {
                0 => self.piece("stand", &["candle"], Spot::Spread),
                1 => self.piece("stand", &["jug"], Spot::Spread),
                2 => self.piece("bench", &[], Spot::Spread),
                3 => self.piece("chest", &[], Spot::Spread),
                _ => {
                    let g = self.heap(0.7, false, &["barrel", "crate"]);
                    self.wall(0.7, &g, Spot::Spread)
                }
            };
        }
    }
    fn empty(&mut self) {
        let n = self.many(30.).clamp(1, 6);
        self.stores(n, &["crate", "sack", "barrel"], Spot::Corner);
        for _ in 0..self.many(40.).clamp(1, 5) {
            let thing = ["stool", "crate", "chair", "sack"];
            let pick = (self.rng.unit() * 4.) as usize;
            let mut g = Group::default();
            g.put(thing[pick], [0.; 2], 0.);
            let yaws = self.loose();
            self.open(&g, &yaws, Spot::Spread);
        }
        if self.chance(0.5) {
            self.piece("table", &["jug"], Spot::Any);
        }
    }
}
