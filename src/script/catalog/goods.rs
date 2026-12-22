//! Furniture and everyday things. Each one takes the character of the hall it
//! stands in, or of `prefab ID table style=dwarven`.
use super::spaces::{block, neat, show};
use super::styles::own::Group;
use super::styles::{beam, cylinder, lathe, loft, plate};
use super::*;
mod outside;
mod seats;
mod stores;

/// One thing of the catalog: centred on the floor at height 0, front towards
/// -Y. Its size is the same in every style, so a plan fits all of them.
pub(super) struct Thing {
    pub name: &'static str,
    /// Width, depth and height in metres.
    pub size: [f64; 3],
    /// Boxes for collisions, one is enough for most.
    pub boxes: usize,
    make: fn(&mut Good),
}
pub(super) const THINGS: [Thing; 12] = [
    Thing {
        name: "table",
        size: [1.8, 0.9, 0.75],
        boxes: 1,
        make: seats::table,
    },
    Thing {
        name: "chair",
        size: [0.5, 0.55, 1.05],
        boxes: 2,
        make: seats::chair,
    },
    Thing {
        name: "bench",
        size: [1.6, 0.4, 0.46],
        boxes: 1,
        make: seats::bench,
    },
    Thing {
        name: "bed",
        size: [1.1, 2.1, 1.0],
        boxes: 2,
        make: seats::bed,
    },
    Thing {
        name: "shelf",
        size: [1.2, 0.4, 1.9],
        boxes: 1,
        make: stores::shelf,
    },
    Thing {
        name: "chest",
        size: [1.0, 0.55, 0.6],
        boxes: 1,
        make: stores::chest,
    },
    Thing {
        name: "barrel",
        size: [0.66, 0.66, 0.9],
        boxes: 1,
        make: stores::barrel,
    },
    Thing {
        name: "crate",
        size: [0.7, 0.7, 0.6],
        boxes: 1,
        make: stores::crate_,
    },
    Thing {
        name: "jug",
        size: [0.2, 0.17, 0.28],
        boxes: 1,
        make: outside::jug,
    },
    Thing {
        name: "candle",
        size: [0.14, 0.14, 0.3],
        boxes: 1,
        make: outside::candle,
    },
    Thing {
        name: "tent",
        size: [3.2, 3.2, 2.5],
        boxes: 8,
        make: outside::tent,
    },
    Thing {
        name: "fence",
        size: [2.0, 0.14, 1.1],
        boxes: 1,
        make: outside::fence,
    },
];
pub(super) fn find(kind: &str) -> Option<&'static Thing> {
    THINGS.iter().find(|t| t.name == kind)
}

/// Colours of the things in one style. `Wood` has its grain upright, `Board`
/// is the same along X. `Frame` is the second, contrasting material.
struct Look {
    style: &'static str,
    prefix: &'static str,
    materials: [(&'static str, &'static str); 6],
}
macro_rules! wood {
    ($color:literal, $scale:literal, $contrast:literal, $axis:literal) => {
        concat!(
            "{\"color\":\"",
            $color,
            "\",\"roughness\":0.74,\"smooth\":30,\"detail\":{\"pattern\":\"bark\",\"scale\":",
            $scale,
            ",\"contrast\":",
            $contrast,
            ",\"bump\":0.1,\"axis\":",
            $axis,
            "}}"
        )
    };
}
const LOOKS: [Look; 11] = [
    Look {
        style: "stone",
        prefix: "ThStoneGood",
        materials: [
            ("Wood", wood!("7a5638", "6", "0.36", "[0,0,1]")),
            ("Board", wood!("7a5638", "6", "0.36", "[1,0,0]")),
            ("Frame", wood!("553923", "6", "0.4", "[0,0,1]")),
            (
                "Metal",
                "2e2c2b detail=oxide frequency=3 contrast=.4 bump=.1 rough=.55 metal=.7",
            ),
            (
                "Cloth",
                "8a7a5c detail=fabric frequency=9 contrast=.34 bump=.12 rough=.94",
            ),
            ("Glow", "ffc466 glow=5,2.2,.45 rough=.4"),
        ],
    },
    Look {
        style: "castle",
        prefix: "ThCastleGood",
        materials: [
            ("Wood", wood!("5d4029", "5", "0.42", "[0,0,1]")),
            ("Board", wood!("5d4029", "5", "0.42", "[1,0,0]")),
            ("Frame", wood!("3f2a1b", "5", "0.42", "[0,0,1]")),
            (
                "Metal",
                "2e2c2b detail=oxide frequency=3 contrast=.4 bump=.12 rough=.56 metal=.7",
            ),
            (
                "Cloth",
                "7d1f22 detail=fabric frequency=9 contrast=.4 bump=.12 rough=.93",
            ),
            ("Glow", "ffc466 glow=5,2.1,.42 rough=.4"),
        ],
    },
    Look {
        style: "temple",
        prefix: "ThTempleGood",
        materials: [
            ("Wood", wood!("7b4e33", "4", "0.26", "[0,0,1]")),
            ("Board", wood!("7b4e33", "4", "0.26", "[1,0,0]")),
            (
                "Frame",
                "eee7d9 detail=stone frequency=1.6 contrast=.14 bump=.02 rough=.42 smooth=34",
            ),
            (
                "Metal",
                "d3a14a detail=oxide frequency=2.5 contrast=.25 bump=.04 rough=.32 metal=.85",
            ),
            (
                "Cloth",
                "6d2f4e detail=fabric frequency=9 contrast=.28 bump=.08 rough=.86",
            ),
            ("Glow", "ffcf80 glow=5,2.5,.7 rough=.4"),
        ],
    },
    Look {
        style: "industrial",
        prefix: "ThIndustrialGood",
        materials: [
            ("Wood", wood!("8c6a47", "6", "0.44", "[0,0,1]")),
            ("Board", wood!("8c6a47", "6", "0.44", "[1,0,0]")),
            (
                "Frame",
                "3e5358 detail=oxide frequency=2.4 contrast=.42 bump=.04 rough=.5 metal=.55 smooth=24",
            ),
            (
                "Metal",
                "b9bec0 detail=oxide frequency=1.8 contrast=.22 bump=.03 rough=.34 metal=.85",
            ),
            (
                "Cloth",
                "5c6148 detail=fabric frequency=9 contrast=.32 bump=.1 rough=.92",
            ),
            ("Glow", "ffe3b0 glow=6,4.4,2.6 rough=.4"),
        ],
    },
    Look {
        style: "timber",
        prefix: "ThTimberGood",
        materials: [
            ("Wood", wood!("9a7450", "6", "0.32", "[0,0,1]")),
            ("Board", wood!("9a7450", "6", "0.32", "[1,0,0]")),
            ("Frame", wood!("5a3f29", "6", "0.38", "[0,0,1]")),
            (
                "Metal",
                "2c2a28 detail=oxide frequency=3 contrast=.4 bump=.1 rough=.55 metal=.7",
            ),
            (
                "Cloth",
                "a8553a detail=fabric frequency=9 contrast=.36 bump=.12 rough=.94",
            ),
            ("Glow", "ffc466 glow=5,2.3,.5 rough=.4"),
        ],
    },
    Look {
        style: "elven",
        prefix: "ThElvenGood",
        materials: [
            ("Wood", wood!("b7a98c", "4", "0.2", "[0,0,1]")),
            ("Board", wood!("b7a98c", "4", "0.2", "[1,0,0]")),
            (
                "Frame",
                "ccccc1 detail=stone frequency=1.6 contrast=.1 bump=.02 rough=.5 smooth=50",
            ),
            (
                "Metal",
                "d6c48c detail=oxide frequency=2.5 contrast=.18 bump=.03 rough=.34 metal=.85 smooth=40",
            ),
            (
                "Cloth",
                "6f8f86 detail=fabric frequency=9 contrast=.2 bump=.06 rough=.8",
            ),
            ("Glow", "ffe0a0 glow=1.8,1.35,.45 rough=.4"),
        ],
    },
    Look {
        style: "dwarven",
        prefix: "ThDwarvenGood",
        materials: [
            ("Wood", wood!("4f3524", "5", "0.42", "[0,0,1]")),
            ("Board", wood!("4f3524", "5", "0.42", "[1,0,0]")),
            (
                "Frame",
                "56616e detail=stone frequency=1.8 contrast=.34 bump=.08 rough=.66 smooth=20",
            ),
            (
                "Metal",
                "b9803f detail=oxide frequency=2.2 contrast=.4 bump=.06 rough=.36 metal=.85 smooth=24",
            ),
            (
                "Cloth",
                "4a3a55 detail=fabric frequency=9 contrast=.36 bump=.12 rough=.92",
            ),
            (
                "Glow",
                "e8902c detail=oxide frequency=9 contrast=.5 bump=.2 rough=.8 smooth=10 glow=1.5,.52,.012",
            ),
        ],
    },
    Look {
        style: "desert",
        prefix: "ThDesertGood",
        materials: [
            ("Wood", wood!("6b4027", "4", "0.38", "[0,0,1]")),
            ("Board", wood!("6b4027", "4", "0.38", "[1,0,0]")),
            (
                "Frame",
                "f1e3c8 detail=stone frequency=2 contrast=.12 bump=.03 rough=.66 smooth=34",
            ),
            (
                "Metal",
                "c98f3d detail=oxide frequency=3 contrast=.3 bump=.04 rough=.34 metal=.85 smooth=30",
            ),
            (
                "Cloth",
                "a5352c detail=fabric frequency=9 contrast=.36 bump=.1 rough=.9",
            ),
            ("Glow", "ffb866 glow=1.9,.86,.24 rough=.5"),
        ],
    },
    Look {
        style: "station",
        prefix: "ThStationGood",
        materials: [
            (
                "Wood",
                "dcd9d0 detail=oxide frequency=.9 contrast=.08 bump=.006 rough=.46 smooth=24",
            ),
            (
                "Board",
                "8d9396 detail=oxide frequency=.9 contrast=.12 bump=.004 rough=.5 metal=.1 smooth=24",
            ),
            (
                "Frame",
                "2c3136 detail=oxide frequency=1.2 contrast=.12 bump=.003 rough=.62 metal=.1 smooth=24",
            ),
            (
                "Metal",
                "aeb3b7 detail=oxide frequency=2 contrast=.14 bump=.01 rough=.28 metal=.85 smooth=40",
            ),
            (
                "Cloth",
                "4d6170 detail=fabric frequency=12 contrast=.16 bump=.05 rough=.88",
            ),
            ("Glow", "dcecff glow=1.6,2.05,2.4 rough=.4"),
        ],
    },
    Look {
        style: "nordic",
        prefix: "ThNordicGood",
        materials: [
            ("Wood", wood!("74573a", "6", "0.34", "[0,0,1]")),
            ("Board", wood!("74573a", "6", "0.34", "[1,0,0]")),
            ("Frame", wood!("3e2c20", "6", "0.36", "[0,0,1]")),
            (
                "Metal",
                "262423 detail=oxide frequency=3 contrast=.4 bump=.12 rough=.6 metal=.5 smooth=40",
            ),
            (
                "Cloth",
                "3b5262 detail=fabric frequency=9 contrast=.34 bump=.12 rough=.93",
            ),
            ("Glow", "ffb04a glow=3.6,1.35,.2 rough=.5"),
        ],
    },
    Look {
        style: "underworld",
        prefix: "ThUnderworldGood",
        materials: [
            (
                "Wood",
                "2b2631 detail=bark frequency=4 contrast=.4 bump=.12 rough=.6 smooth=20",
            ),
            (
                "Board",
                "484355 detail=stone frequency=1.8 contrast=.45 bump=.1 rough=.46 smooth=16",
            ),
            (
                "Frame",
                "cdbea8 detail=stone frequency=2.4 contrast=.32 bump=.06 rough=.58 smooth=30",
            ),
            (
                "Metal",
                "3b3735 detail=oxide frequency=3 contrast=.4 bump=.1 rough=.5 metal=.6",
            ),
            (
                "Cloth",
                "5e1a2a detail=fabric frequency=9 contrast=.4 bump=.12 rough=.9",
            ),
            ("Glow", "5fd8a0 glow=.18,1.7,.8 rough=.4"),
        ],
    },
];

/// Roles of a look and the lines of its materials, for own styles.
pub(super) fn look(style: &str) -> Vec<(String, String)> {
    let look = LOOKS.iter().find(|l| l.style == style).unwrap_or(&LOOKS[0]);
    let all = look.materials.iter();
    all.map(|(role, s)| (role.to_string(), declare(role, s)))
        .collect()
}
/// Further materials that single things bring along.
pub(super) fn extras(style: &str) -> Vec<(String, String)> {
    let look = LOOKS.iter().find(|l| l.style == style).unwrap_or(&LOOKS[0]);
    let mut all = std::collections::BTreeMap::new();
    for thing in &THINGS {
        let mut g = Good::new(look, thing, Quality::Hero);
        (thing.make)(&mut g);
        for (name, s) in g.own {
            let role = name.strip_prefix(look.prefix).unwrap_or(&name).to_owned();
            let line = declare(&role, &s);
            all.insert(role, line);
        }
    }
    all.into_iter().collect()
}
fn declare(name: &str, settings: &str) -> String {
    let cmd = if settings.starts_with('{') {
        "material"
    } else {
        "mat"
    };
    format!("{cmd} {name} {settings}")
}

/// A thing under construction. The makers append lines of TheoScript.
struct Good {
    /// Name of the style, `stone` for plain country furniture.
    style: &'static str,
    prefix: &'static str,
    q: Quality,
    size: [f64; 3],
    rng: Rng,
    text: String,
    /// Further materials of this thing: name and settings.
    own: Vec<(String, String)>,
}
impl Good {
    fn new(look: &Look, thing: &Thing, q: Quality) -> Self {
        Self {
            style: look.style,
            prefix: look.prefix,
            q,
            size: thing.size,
            rng: Rng(seed(thing.name, 0x600d)),
            text: String::new(),
            own: vec![],
        }
    }
    /// `Wood`, `Board`, `Frame`, `Metal`, `Cloth` or `Glow` of this style.
    fn mat(&self, role: &str) -> String {
        format!("{}{role}", self.prefix)
    }
    /// A material only this kind of thing needs. `role` starts with its name,
    /// such as `JugGlaze`. `settings` are those of a `mat` line.
    fn own(&mut self, role: &str, settings: &str) -> String {
        let name = self.mat(role);
        if !self.own.iter().any(|(n, _)| *n == name) {
            self.own.push((name.clone(), settings.into()));
        }
        name
    }
    fn add(&mut self, lines: &str) {
        self.text += lines;
        if !lines.is_empty() && !lines.ends_with('\n') {
            self.text.push('\n');
        }
    }
}

impl Area {
    /// Define `kind` as model `name`. Without `style` it follows the hall.
    pub(super) fn good(
        &mut self,
        name: &str,
        thing: &'static Thing,
        style: Option<&str>,
        options: &str,
    ) -> Result<()> {
        ident(name)?;
        let style = style.unwrap_or(if self.mood.is_empty() {
            "stone"
        } else {
            &self.mood
        });
        let style = self.base(style);
        let Some(look) = LOOKS.iter().find(|l| l.style == style) else {
            let all: Vec<_> = LOOKS.iter().map(|l| l.style).collect();
            return Err(error(format!("use style={}", all.join(", "))).detail("option", "style"));
        };
        let mut g = Good::new(look, thing, self.quality);
        (thing.make)(&mut g);
        let mut all: Vec<_> = look
            .materials
            .iter()
            .map(|(role, s)| (g.mat(role), (*s).to_owned()))
            .collect();
        all.append(&mut g.own);
        for (mat, settings) in all {
            let used = g.text.split([' ', '/', '\n', '=']).any(|w| w == mat);
            if used && self.dye(Group::Good, look.prefix, &mat, &declare(&mat, &settings))? {
                continue;
            }
            if used && !self.overrides.contains(&mat) && self.made.insert(format!("{mat} good")) {
                self.emit(&declare(&mat, &settings))?;
            }
        }
        let boxes = if options
            .split_ascii_whitespace()
            .any(|s| s.starts_with("colliders="))
        {
            String::new()
        } else {
            format!(" colliders={}", thing.boxes)
        };
        self.emit(&format!("model {name}{options}{boxes}\n{}end", g.text))
    }
}
