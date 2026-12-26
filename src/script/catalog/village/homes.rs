//! The houses of a village: what stands in them and how large they are.
//! Few sizes of rooms in many arrangements, so that houses share their walls.
use super::*;

/// What a house is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Use {
    Church,
    Hall,
    Inn,
    Smithy,
    Bakery,
    Store,
    Farm,
    Barn,
    Home,
}
impl Use {
    pub fn name(self) -> &'static str {
        match self {
            Self::Church => "Church",
            Self::Hall => "Townhall",
            Self::Inn => "Inn",
            Self::Smithy => "Smithy",
            Self::Bakery => "Bakery",
            Self::Store => "Store",
            Self::Farm => "Farm",
            Self::Barn => "Barn",
            Self::Home => "House",
        }
    }
    pub fn sign(self) -> Option<&'static str> {
        Some(match self {
            Self::Inn => "inn_sign",
            Self::Smithy => "smithy_sign",
            Self::Bakery => "bakery_sign",
            Self::Store => "store_sign",
            _ => return None,
        })
    }
}

/// Thickness of a wall with its eaves on both sides of a doorway.
const WALL: f64 = 0.35;
/// How far roofs and sills reach over the walls.
const EAVES: f64 = 0.55;

#[derive(Clone, Debug, Default)]
pub(super) struct Design {
    /// Lines between `building` and `end`.
    pub rooms: Vec<String>,
    /// x0, x1, y0, y1 of each room on the ground with walls and eaves.
    pub rects: Vec<[f64; 4]>,
    /// Lines behind the building, for example benches in a nave.
    pub after: Vec<String>,
    /// Front of the first room.
    pub front: f64,
    /// Free sizes by name, for rooms beside them.
    free: Vec<(&'static str, [f64; 4])>,
}
impl Design {
    /// The first room, with its middle at the origin.
    fn first(name: &'static str, [w, d, h]: [f64; 3], more: &str) -> Self {
        let mut s = Self {
            front: -0.5 * d - EAVES,
            ..Self::default()
        };
        s.rooms.push(format!("room {name} {w},{d},{h}{more}"));
        s.place(name, [-0.5 * w, 0.5 * w, -0.5 * d, 0.5 * d]);
        s
    }
    fn place(&mut self, name: &'static str, r: [f64; 4]) {
        self.free.push((name, r));
        self.rects
            .push([r[0] - EAVES, r[1] + EAVES, r[2] - EAVES, r[3] + EAVES]);
    }
    /// Another room. `side` is right, left or behind, `shift` the end of the
    /// wall it lines up with.
    fn beside(
        mut self,
        name: &'static str,
        [w, d, h]: [f64; 3],
        side: &str,
        of: &str,
        shift: &str,
        more: &str,
    ) -> Self {
        let r = self
            .free
            .iter()
            .find(|f| f.0 == of)
            .map_or([0.; 4], |f| f.1);
        let gap = 2. * WALL;
        let along = |lo: f64, hi: f64, long: f64| match shift {
            "front" | "left" => lo,
            "behind" | "right" => hi - long,
            _ => 0.5 * (lo + hi - long),
        };
        let (x, y) = match side {
            "right" => (r[1] + gap, along(r[2], r[3], d)),
            "left" => (r[0] - gap - w, along(r[2], r[3], d)),
            _ => (along(r[0], r[1], w), r[3] + gap),
        };
        let shift = if shift.is_empty() {
            String::new()
        } else {
            format!(" shift={shift}")
        };
        self.rooms
            .push(format!("room {name} {w},{d},{h} {side}={of}{shift}{more}"));
        self.place(name, [x, x + w, y, y + d]);
        self
    }
    /// A round tower or apse, of a width and a height for each floor.
    fn round(
        mut self,
        name: &'static str,
        [w, h]: [f64; 2],
        side: &str,
        of: &str,
        shift: &str,
        more: &str,
    ) -> Self {
        self = self.beside(name, [w, w, h], side, of, shift, "");
        let line = self.rooms.last_mut().expect("the room of the tower");
        let words = line.splitn(4, ' ').nth(3).unwrap_or("").to_owned();
        *line = format!("tower {name} {w},{h} {words}{more} furnish=none");
        self
    }
    fn above(mut self, name: &str, [w, d, h]: [f64; 3], of: &str, more: &str) -> Self {
        self.rooms
            .push(format!("room {name} {w},{d},{h} above={of}{more}"));
        self
    }
    /// Outer edges of the whole house.
    pub fn bounds(&self) -> [f64; 4] {
        let edge = |k: usize, low: bool| {
            let all = self.rects.iter().map(|r| r[k]);
            if low {
                all.fold(f64::INFINITY, f64::min)
            } else {
                all.fold(f64::NEG_INFINITY, f64::max)
            }
        };
        [edge(0, true), edge(1, false), edge(2, true), edge(3, false)]
    }
}

fn swap(side: &str) -> &'static str {
    if side == "left" { "right" } else { "left" }
}
/// The rooms of one house. `n` counts the houses of the same kind, so that
/// neighbours differ, `rich` those near the market with more floors.
pub(super) fn design(usage: Use, town: bool, n: usize, rich: bool, rng: &mut Rng) -> Design {
    const M: [f64; 3] = [8., 9., 3.];
    const S: [f64; 3] = [6., 8., 3.];
    const W: [f64; 3] = [11., 7., 3.];
    const C: [f64; 3] = [6., 6., 3.];
    let up = |r: [f64; 3]| [r[0], r[1], 2.8];
    let side = rng.pick("left/right");
    let end = rng.pick("front/behind");
    let f = |kind: &str| format!(" furnish={kind}");
    match usage {
        Use::Church => {
            let mut s = Design::first(
                "Nave",
                [9., 18., 7.],
                " windows=tall roof=pitched furnish=none",
            )
            .round(
                "Steeple",
                [5.2, 4.4],
                side,
                "Nave",
                "front",
                " floors=3 top=spire",
            )
            .round(
                "Apse",
                [7.2, 6.],
                "behind",
                "Nave",
                "",
                " sides=8 floors=1 top=spire door=2.4",
            );
            for i in 0..6 {
                let y = -5.2 + 1.9 * f64::from(i);
                for x in [-2., 2.] {
                    s.after.push(format!("put bench {x},{} in=Nave", neat(y)));
                }
            }
            s.after.push("put altar 0,.9 in=Apse yaw=180".into());
            for x in [-3.2, 3.2] {
                s.after.push(format!("put brazier {x},7.4 in=Nave"));
            }
            s.after.push("put lectern 2.2,6.6 in=Nave yaw=180".into());
            s.after.push("put rug 0,7.2 in=Nave".into());
            s
        }
        Use::Hall => Design::first("Hall", [11., 14., 4.5], &f("dining"))
            .above("Council", [11., 14., 3.6], "Hall", &f("study"))
            .beside("Archive", C, side, "Hall", "behind", &f("library")),
        Use::Inn => Design::first("Taproom", [11., 12., 3.2], &f("tavern"))
            .above("Lodgings", [11., 12., 2.8], "Taproom", &f("dormitory"))
            .beside("Kitchen", C, side, "Taproom", "behind", &f("kitchen"))
            .beside("Cellarage", C, "behind", "Taproom", swap(side), &f("store")),
        Use::Smithy => Design::first("Forge", M, &f("workshop"))
            .beside("Parlour", C, side, "Forge", "behind", &f("dining"))
            .beside("Chamber", C, "behind", "Forge", "", &f("bedroom")),
        Use::Bakery => Design::first("Bakehouse", M, &f("kitchen"))
            .above("Chamber", up(M), "Bakehouse", &f("bedroom"))
            .beside("Flour", C, "behind", "Bakehouse", "", &f("store")),
        Use::Store => Design::first("Shop", M, &f("store"))
            .above("Chamber", up(M), "Shop", &f("bedroom"))
            .beside("Stock", C, side, "Shop", "behind", &f("store")),
        Use::Farm => Design::first(
            "Parlour",
            [11., 7., 3.],
            &format!(" along=x{}", f("dining")),
        )
        .beside("Kitchen", C, "behind", "Parlour", side, &f("kitchen"))
        .beside("Chamber", C, swap(side), "Parlour", "behind", &f("bedroom")),
        Use::Barn => Design::first("Barn", [8., 9., 3.], " windows=none furnish=store"),
        // Narrow houses stand with their gable to the street of a town.
        Use::Home if town => {
            let tall = rich || n % 3 == 0;
            match n % 4 {
                0 => Design::first("Parlour", S, &f("kitchen"))
                    .beside("Pantry", C, "behind", "Parlour", "", &f("store"))
                    .above("Chamber", up(S), "Parlour", &f("bedroom")),
                1 => {
                    let s = Design::first("Parlour", M, &f("dining"))
                        .beside("Kitchen", C, "behind", "Parlour", side, &f("kitchen"))
                        .above("Chamber", up(M), "Parlour", &f("bedroom"));
                    if tall {
                        s.above("Attic", up(M), "Chamber", &f("study"))
                    } else {
                        s
                    }
                }
                2 => Design::first("Workshop", S, &f("workshop"))
                    .above("Chamber", up(S), "Workshop", &f("bedroom"))
                    .beside("Kitchen", C, "behind", "Workshop", "", &f("kitchen")),
                _ => Design::first("Parlour", M, &f("dining")).above(
                    "Chamber",
                    up(M),
                    "Parlour",
                    &f("bedroom"),
                ),
            }
        }
        Use::Home => match (n % 6, rich) {
            (0, _) => Design::first("Parlour", M, &f("dining"))
                .beside("Kitchen", C, side, "Parlour", end, &f("kitchen"))
                .above("Chamber", up(M), "Parlour", &f("bedroom")),
            (1, _) => Design::first("Parlour", W, &format!(" along=x{}", f("dining"))).beside(
                "Chamber",
                C,
                "behind",
                "Parlour",
                side,
                &f("bedroom"),
            ),
            (2, _) => Design::first("Parlour", S, &f("kitchen")).beside(
                "Chamber",
                C,
                "behind",
                "Parlour",
                "",
                &f("bedroom"),
            ),
            (3, true) => Design::first("Parlour", M, &f("dining"))
                .above("Chamber", up(M), "Parlour", &f("bedroom"))
                .beside("Kitchen", C, "behind", "Parlour", "", &f("kitchen")),
            (3, _) => Design::first("Parlour", M, &f("dining")).beside(
                "Chamber",
                C,
                side,
                "Parlour",
                end,
                &f("bedroom"),
            ),
            (4, _) => Design::first("Parlour", S, &f("kitchen")).above(
                "Chamber",
                up(S),
                "Parlour",
                &f("bedroom"),
            ),
            _ => Design::first("Parlour", M, &f("kitchen"))
                .beside("Chamber", C, "behind", "Parlour", side, &f("bedroom"))
                .beside("Workshop", C, side, "Parlour", "front", &f("workshop")),
        },
    }
}
