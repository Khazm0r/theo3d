//! Doorways between rooms and the hooks for the outside, see the top of
//! `styles`. The plain doorway below serves every style without its own.
use super::*;

/// Text of two models: parts of `solid` collide, `trim` does not.
#[derive(Default)]
pub(super) struct Drawn {
    pub solid: String,
    pub trim: String,
}
/// A piece of wall as a hook gets it. All lengths are in metres.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // Some fields only serve the hooks of single styles.
pub(super) struct Span {
    pub length: f64,
    /// Upper edge of the wall.
    pub height: f64,
    pub thick: f64,
    /// Another room hides the outside below this height.
    pub low: f64,
    /// The roof of that room may reach up to here.
    pub crest: f64,
    /// Doorway or window, `mid` from the start of the span.
    pub hole: Option<Hole>,
    /// The hole is a doorway.
    pub door: bool,
    /// Part of an end wall, not of a side wall.
    pub end: bool,
    /// The other side lies outdoors.
    pub outside: bool,
    /// For `roof`: the bay reaches the near or the far end wall, and the roof
    /// goes on over it. For `gable`: which of both it is.
    pub ends: [bool; 2],
    /// Where it starts along its wall or roof, and how long that is.
    pub at: [f64; 2],
    /// A passage behind this doorway shows the back of the wall: from, to and
    /// height.
    pub way: Option<[f64; 3]>,
    /// Where the piece starts, and the length of its wall or roof.
    pub from: f64,
    pub whole: f64,
    /// The room stands on another one above the ground.
    pub raised: bool,
    /// Another room stands on this one.
    pub covered: bool,
    /// Under a covered room: this edge of its ceiling lies free.
    pub deck: bool,
    /// How far a roof may go on before and behind this piece, 0 where another
    /// piece follows.
    pub reach: [f64; 2],
    /// A roof there whose slope this one runs into: its walls, then its width.
    pub valley: [Option<[f64; 2]>; 2],
    /// Height of the rooms to the left and right of a gable or a bay of a roof.
    pub beside: [f64; 2],
    pub around: Around,
}
impl Span {
    /// A plain wall. The rest is up to the caller.
    pub const WALL: Self = Self {
        length: 0.,
        height: 0.,
        thick: 0.,
        low: 0.,
        crest: 0.,
        hole: None,
        door: false,
        end: false,
        outside: false,
        from: 0.,
        whole: 0.,
        raised: false,
        covered: false,
        deck: false,
        reach: [0.; 2],
        valley: [None; 2],
        beside: [0.; 2],
        ends: [false; 2],
        at: [0.; 2],
        way: None,
        around: Around {
            lift: 0.,
            over: false,
            porch: 0.,
            ends: [Edge::Inside; 2],
            beside: [0.; 2],
            bay: [0; 2],
            main: false,
        },
    };
}
/// How the outside of a wall or roof ends on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Edge {
    /// The next piece goes on.
    #[default]
    Inside,
    /// A corner that the hook `corner` draws, or an end with a `gable`.
    Corner,
    /// The same place where a higher room hides that hook.
    Blunt,
}
/// What the outside of a building looks like around one span.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Around {
    /// How far the floor of the entrance stands above the ground.
    pub lift: f64,
    /// The storey above the room stands on this wall as well.
    pub over: bool,
    /// Free ground before an entrance in this wall, 0 without one.
    pub porch: f64,
    /// Start and end of the span. Only for `facade`, `eaves` and `roof`.
    pub ends: [Edge; 2],
    /// Height of the rooms at a corner, in the direction of X and of Y. For
    /// `gable` those that stand beside its start and its end.
    pub beside: [f64; 2],
    /// Number of the bay and of all bays.
    pub bay: [usize; 2],
    /// The largest room below the sky.
    pub main: bool,
}
/// Parts of a wall drawn for the room, turned to the outside of a facade.
/// `y` of the drawing lies at `shift - y`.
pub(super) fn outwards(text: &str, shift: f64) -> String {
    let turn = |p: &str| {
        let mut v: Vec<_> = p.split(',').map(str::to_owned).collect();
        if let Some(y) = v.get(1).and_then(|y| y.parse::<f64>().ok()) {
            v[1] = neat(shift - y).to_string();
        }
        v.join(",")
    };
    let mut out = String::new();
    for line in text.lines() {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        out += " ";
        for (i, w) in words.iter().enumerate() {
            out += " ";
            // Both ends of a beam are points, other shapes start with one.
            let point = i == 2 || i == 3 && words[0] == "beam";
            out += &if words[0] == "loft" && i > 1 {
                let ring: Vec<_> = w.split('|').rev().map(turn).collect();
                ring.join("|")
            } else if point {
                turn(w)
            } else {
                (*w).to_owned()
            };
        }
        out += "\n";
    }
    out
}
/// Where a room stands. Hooks for the outside find it in `kit.place`.
#[derive(Clone, Debug, Default)]
pub(super) struct Place {
    /// Height of the floor above that of the first room.
    pub z: f64,
    /// Another room lies below, or above.
    pub raised: bool,
    pub covered: bool,
    /// Part of a corridor.
    pub passage: bool,
    /// End walls, near and far.
    pub caps: [bool; 2],
    /// Rooms behind each wall: near, right, far, left. Their range along it as
    /// in a span, then their free height above this floor.
    pub near: [Vec<([f64; 2], f64)>; 4],
    /// How high the roofs of these rooms reach, in the same order.
    pub crests: [Vec<f64>; 4],
    /// Outlines of the rooms above, x0, x1, y0, y1 from the middle.
    pub above: Vec<[f64; 4]>,
}
pub(super) type Steps = fn(&Kit<'_>, [f64; 3], usize) -> String;
pub(super) type Draw = fn(&mut Kit<'_>, &Span) -> Drawn;
#[derive(Clone, Copy)]
pub(super) struct Hooks {
    pub doorway: Option<Draw>,
    pub facade: Option<Draw>,
    pub corner: Option<Draw>,
    pub eaves: Option<Draw>,
    pub gable: Option<Draw>,
    pub roof: Option<Draw>,
    /// Lay a floor where a storey is smaller than the room below it.
    pub terrace: bool,
    pub whole: Option<Draw>,
    /// The underside of one bay, unless another room lies below.
    pub below: Option<Draw>,
    /// The rail around an opening in the floor along X, with a height of 1 m.
    pub rail: Option<fn(&Kit<'_>, f64) -> String>,
    /// More parts of a flight of stairs: its width, run and rise, then the
    /// number of steps. X runs across it, Y forwards.
    pub steps: Option<Steps>,
    /// A free side of stairs in the lower room, see `flights`.
    pub side: Option<fn(&Kit<'_>, &super::flights::Side) -> String>,
    /// Materials that only connected rooms need.
    pub materials: &'static str,
}
impl Hooks {
    pub const NONE: Self = Self {
        doorway: None,
        facade: None,
        corner: None,
        eaves: None,
        gable: None,
        roof: None,
        terrace: false,
        whole: None,
        below: None,
        rail: None,
        steps: None,
        side: None,
        materials: "",
    };
}

/// Materials of the plain parts of a style, by role.
pub(super) struct Plain {
    pub wall: String,
    /// Foot of the walls.
    pub base: String,
    /// Below the steps.
    pub stairs: String,
    pub trim: String,
    pub floor: String,
    pub ceiling: String,
    /// Beams below a storey, and rails.
    pub joist: String,
    /// Height, length and depth of the joints of its stones or boards.
    courses: [f64; 3],
}
impl Plain {
    pub fn courses(&self) -> [f64; 3] {
        self.courses
    }
}

impl Kit<'_> {
    pub(super) fn plain(&self) -> Plain {
        let (names, courses) = match self.style.name {
            "stone" => (
                ["Wall", "Trim", "Trim", "Floor", "HouseBoard"],
                [0., 0., 0.],
            ),
            "castle" => (
                ["Wall", "Stone", "Trim", "Floor", "Plank"],
                [0.38, 0.84, 0.045],
            ),
            "temple" => (
                ["Wall", "Trim", "Trim", "Floor", "Coffer"],
                [0.62, 1.4, 0.02],
            ),
            "industrial" => (
                ["Brick", "Concrete", "Frame", "Floor", "Deck"],
                [0., 0., 0.],
            ),
            "timber" => (
                ["Board", "Stone", "Post", "Floor", "Plank"],
                [0.24, 3.2, 0.02],
            ),
            "elven" => (["Wall", "Trim", "Trim", "Floor", "Shell"], [0., 0., 0.]),
            "dwarven" => (
                ["Wall", "Stone", "Trim", "Floor", "Stone"],
                [0.7, 1.5, 0.05],
            ),
            "desert" => (["Wall", "Clay", "Trim", "Floor", "Wood"], [0., 0., 0.]),
            "station" => (
                ["Panel", "Frame", "Frame", "Floor", "Shade"],
                [0.9, 1.5, 0.025],
            ),
            "nordic" => (
                ["Wall", "Stone", "Post", "Plank", "Plank"],
                [0.26, 3.4, 0.03],
            ),
            _ => (
                ["Wall", "Stone", "Bone", "Floor", "Stone"],
                [0.55, 1.1, 0.05],
            ),
        };
        let [wall, base, trim, floor, ceiling] = names.map(|r| self.mat(r));
        let joist = match self.style.name {
            "stone" => self.mat("HouseBeam"),
            "castle" => self.mat("Beam"),
            _ => trim.clone(),
        };
        let stairs = match self.style.name {
            "timber" | "nordic" => wall.clone(),
            _ => base.clone(),
        };
        Plain {
            joist,
            stairs,
            wall,
            base,
            trim,
            floor,
            ceiling,
            courses,
        }
    }

    /// Draw one hook with the same random numbers for equal spans.
    pub(super) fn hook(&mut self, draw: Draw, span: &Span) -> Drawn {
        self.rng = Rng(seed("hook", 0x51e5));
        draw(self, span)
    }
    pub(super) fn doorway(&mut self, span: &Span) -> Drawn {
        let draw = self
            .style
            .hooks
            .doorway
            .unwrap_or(|k, s| k.plain_doorway(s));
        self.hook(draw, span)
    }

    /// A wall in the stones or boards of the style with a framed opening, or
    /// without one behind stairs.
    fn plain_doorway(&mut self, s: &Span) -> Drawn {
        let p = self.plain();
        let (l, h, t) = (s.length, s.height, s.thick);
        let fine = self.q != Quality::Blockout;
        let [tall, long, joint] = p.courses;
        let relief = if fine { joint } else { 0. };
        let mut solid = self.wall(&p.wall, l, h, [relief, t], s.hole, 0.);
        let rim = s.hole.map_or(0., |o| {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            (0.16 * o.half).clamp(0.1, 0.32).min(0.7 * room)
        });
        let foot = (0.05 * h).clamp(0.12, 0.6);
        let mut trim = String::new();
        if relief > 0. {
            let c = Courses {
                height: tall,
                length: long,
                relief,
                bevel: 0.6 * relief,
                rough: 0.6,
            };
            let cut = s.hole.map(|o| (o, 0.6 * rim));
            trim += &self.courses(&[&p.wall], l, [foot, h], cut, &c);
        }
        // The foot of the wall runs up to the frame.
        let front = -0.03;
        let feet = s.hole.map_or(vec![[0., l]], |o| {
            let half = o.half + 0.5 * rim;
            vec![[0., o.mid - half], [o.mid + half, l]]
        });
        for [x, y] in feet {
            if y - x > 0.01 {
                trim += &block(&p.base, [x, front, 0.], [y, relief + 0.02, foot]);
            }
        }
        if h - s.hole.map_or(0., |o| o.top()) - rim > 0.25 {
            let band = (0.03 * h).clamp(0.08, 0.3);
            trim += &block(&p.trim, [0., front, h - band], [l, relief + 0.02, h]);
        }
        if let Some(o) = s.hole {
            // A step stone closes the floor between two rooms.
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&p.base, [a, 0., -0.1], [b, t, 0.]);
            let back = if s.outside { t + 0.06 } else { t };
            trim += &self.frame(&p.trim, o, -0.01, rim, [-0.07, back]);
            if fine {
                trim += &self.frame(&p.trim, o, 0.99 * rim, 0.28 * rim, [-0.1, relief + 0.02]);
            }
        }
        Drawn { solid, trim }
    }
}
