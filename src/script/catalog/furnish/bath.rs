//! Rooms to wash in: a tub with all that belongs beside it, and in a large
//! room a bath house around a pool.
use super::*;
use goods::bath::LARGE;

/// Whether a name in small letters means such a room.
fn named(low: &str) -> bool {
    const PARTS: [&str; 5] = ["badezimmer", "badehaus", "therme", "waschraum", "washroom"];
    // `Bad` and `Grosses_Bad2` are baths, `Badlands` and `Ballad` are not.
    let last = low
        .trim_end_matches(|c: char| !c.is_alphabetic())
        .rsplit(|c: char| !c.is_alphabetic())
        .next();
    // `Bath`, `Baths`, `Bathroom`, but neither `Bathory` nor `Sabbath`.
    let bath = low.match_indices("bath").any(|(i, _)| {
        let word = low[i + 4..].split(|c: char| !c.is_alphabetic()).next();
        let whole = ["", "s", "room", "rooms", "house", "hall", "chamber"];
        !low[..i].ends_with("sab") && word.is_some_and(|w| whole.contains(&w))
    });
    last == Some("bad") || bath || PARTS.iter().any(|p| low.contains(p))
}

/// Rooms that ask for `auto` and are called a bath.
pub(super) fn named_so(wishes: &[Wish]) -> Vec<usize> {
    let all = wishes.iter().enumerate();
    all.filter(|(_, w)| w.kind == "auto" && !w.floor.passage)
        .filter(|(_, w)| named(&w.name.to_ascii_lowercase()))
        .map(|(i, _)| i)
        .collect()
}

const STRAIGHT: [f64; 4] = [0., 90., 180., 270.];

impl Den<'_> {
    /// The way of the longer side.
    fn length(&self) -> [f64; 2] {
        if self.half[0] > self.half[1] {
            [0., 180.]
        } else {
            [90., 270.]
        }
    }
    /// A tub at a wall. What stands beside it is left out piece by piece
    /// where the room is too narrow for all.
    fn tub(&mut self, spot: Spot) -> bool {
        let [w, d, _] = goods::shape("tub", 0).size;
        let side = if self.chance(0.5) { 1. } else { -1. };
        let turn = self.rng.between(0., 360.);
        for more in (0..3).rev() {
            let mut g = Group::default();
            let i = g.put("tub", [0., -0.5 * d - 0.01], 0.);
            g.used(i);
            let mut wide = w;
            if more > 0 {
                // Within reach, but not where someone climbs out.
                g.rug("mat", [-0.15 * side, -d - 0.36], 90.);
                g.put("bucket", [side * 0.62, -d - 0.24], turn);
            }
            if more > 1 {
                let x = side * (0.5 * w + 0.32);
                let i = g.put("stand", [x, -0.27], 0.);
                self.top(&mut g, i, "candle", [0.1, 0.08], 0.);
                self.top(&mut g, i, "jug", [-0.09, -0.05], 30.);
                wide += 1.2;
            }
            if self.wall(wide, &g, spot) {
                return true;
            }
        }
        false
    }
    /// One of the things for a bath with its back at a wall.
    fn fixture(&mut self, thing: &'static str, spot: Spot) -> bool {
        let [w, d, _] = goods::shape(thing, 0).size;
        let mut g = Group::default();
        let i = g.put(thing, [0., -0.5 * d - 0.01], 0.);
        g.used(i);
        self.wall(w, &g, spot)
    }
    /// Stands with bowls side by side, with mats before them.
    fn washing(&mut self, most: usize, spot: Spot) -> bool {
        let [w, d, _] = goods::shape("washstand", 0).size;
        let step = w + 0.12;
        for n in (1..=most).rev() {
            let mut g = Group::default();
            for k in 0..n {
                let x = (k as f64 - 0.5 * (n - 1) as f64) * step;
                let i = g.put("washstand", [x, -0.5 * d - 0.01], 0.);
                g.used(i);
            }
            if self.wall(step * n as f64, &g, spot) {
                return true;
            }
        }
        false
    }
    /// The large basin in the middle, with room to walk around it.
    fn pool(&mut self, spot: Spot) -> bool {
        let yaws = self.length();
        for form in [LARGE, 0] {
            let [w, d, _] = goods::shape("pool", form).size;
            if form == LARGE && self.area() < 85. {
                continue;
            }
            let mut g = Group::default();
            g.form("pool", form, [0.; 2], 0.);
            let i = g.form("water", form, [0.; 2], 0.);
            g.items[i].base = false;
            for [x, y] in [[0., 1.], [0., -1.], [1., 0.], [-1., 0.]] {
                let at = [x * (0.5 * w + 0.5), y * (0.5 * d + 0.5)];
                g.marks.push((at, 0.45));
            }
            if self.open(&g, &yaws, spot) {
                return true;
            }
        }
        false
    }
    /// Pails and a stool that someone left on the floor.
    fn pails(&mut self) -> bool {
        let mut g = Group::default();
        g.seat("stool", [0.; 2], 0.);
        for x in [-0.42, 0.44] {
            if self.chance(0.7) {
                let turn = self.rng.between(0., 360.);
                g.put("bucket", [x, self.sway(0.12)], turn);
            }
        }
        self.wall(1.3, &Self::moved(&g, [0., -0.3], 0.), Spot::Spread)
    }

    pub(super) fn bath(&mut self) {
        let house = self.area() > 42.;
        let pool = house && self.pool(Spot::Middle);
        let tubs = if pool {
            self.many(60.).min(4)
        } else {
            self.many(24.).clamp(1, 6)
        };
        for k in 0..tubs {
            let spot = if k == 0 && !pool {
                Spot::Far
            } else {
                Spot::Spread
            };
            if k == 0 && !pool {
                self.must(|den| den.tub(spot));
            } else if !self.tub(spot) {
                break;
            }
        }
        let n = self.many(34.).clamp(1, 5);
        for k in 0..n {
            let most = if self.area() > 30. { 2 } else { 1 };
            if k == 0 {
                self.must(|den| den.washing(most, Spot::Spread));
            } else {
                self.washing(most, Spot::Spread);
            }
        }
        if house {
            self.must(|den| den.piece("bench", &[], Spot::Row));
        }
        for _ in 0..self.many(24.).clamp(1, 6) {
            self.fixture("towels", Spot::Spread);
        }
        if self.area() > 20. {
            self.hearth(false, Spot::Spread);
        }
        // People rest along the walls, the floor stays open.
        for _ in 0..self.many(13.).min(12) {
            if !self.piece("bench", &[], Spot::Row) {
                break;
            }
        }
        for _ in 0..self.many(16.).clamp(1, 6) {
            self.pails();
        }
        if self.area() > 12. {
            self.piece("chest", &[], Spot::Corner);
        }
        for _ in 0..self.many(40.).min(4) {
            self.piece("stand", &["candle"], Spot::Corner);
        }
    }
    /// The same on board: cabins with showers, basins and lockers.
    pub(super) fn washroom(&mut self) {
        let pool = self.area() > 42. && self.pool(Spot::Middle);
        if !pool && self.area() > 7. {
            self.must(|den| den.tub(Spot::Far));
        }
        let yaws = self.length();
        let cabin = goods::shape("shower", 0).size;
        for k in 0..self.many(22.).clamp(1, 5) {
            let most = if self.area() > 24. { 3 } else { 1 };
            let done = (1..=most).rev().any(|n| {
                let mut g = Group::default();
                for i in 0..n {
                    let x = (i as f64 - 0.5 * (n - 1) as f64) * (cabin[0] + 0.01);
                    let i = g.put("shower", [x, -0.5 * cabin[1] - 0.01], 0.);
                    g.used(i);
                }
                self.wall(n as f64 * (cabin[0] + 0.01), &g, Spot::Spread)
                    // Only the first ones may stand free.
                    || k == 0 && self.area() > 24. && self.open(&g, &yaws, Spot::Spread)
            });
            if !done {
                if k == 0 && !pool {
                    self.must(|den| den.tub(Spot::Any));
                }
                break;
            }
        }
        for k in 0..self.many(30.).clamp(1, 5) {
            let most = if self.area() > 30. { 3 } else { 1 };
            if k == 0 {
                self.must(|den| den.washing(most, Spot::Spread));
            } else {
                self.washing(most, Spot::Spread);
            }
        }
        for _ in 0..self.many(26.).clamp(1, 5) {
            self.fixture("towels", Spot::Spread);
        }
        for _ in 0..self.many(16.).min(10) {
            if !self.piece("bench", &[], Spot::Row) {
                break;
            }
        }
        for _ in 0..self.many(30.).min(4) {
            self.piece("wardrobe", &[], Spot::Spread);
        }
        // Lockers find no wall between low windows, but stand free as well.
        if self.area() > 30. && !self.items.iter().any(|i| i.thing == "wardrobe") {
            let mut g = Group::default();
            for side in [0., 180.] {
                let i = g.put("wardrobe", turned(side, [0., -0.31]), side);
                g.used(i);
            }
            self.open(&g, &STRAIGHT, Spot::Spread);
        }
        if self.area() > 12. {
            self.piece("chest", &[], Spot::Corner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn names_of_baths() {
        for yes in [
            "Bad",
            "Bad2",
            "Grosses_Bad",
            "Badezimmer",
            "Bath",
            "Bathroom2",
            "Baths",
            "NorthBath",
            "Bath_1",
            "Therme",
            "Thermenhalle",
            "Waschraum",
            "Crew_Washroom",
        ] {
            assert!(named(&yes.to_ascii_lowercase()), "{yes}");
        }
        for no in [
            "Badlands",
            "Ballad",
            "Badger",
            "Bathory",
            "Sabbath",
            "Batholith",
            "Forbade",
            "Bar",
            "Washington",
            "Thermometer",
            "Hall",
        ] {
            assert!(!named(&no.to_ascii_lowercase()), "{no}");
        }
    }
}
