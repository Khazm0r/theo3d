//! Furniture and everyday things. Each one takes the character of the hall it
//! stands in, or of `prefab ID table style=dwarven`.
use super::spaces::{block, neat, show};
use super::styles::own::Group;
use super::styles::{beam, cylinder, lathe, loft, plate};
use super::*;
pub(super) mod doors;
mod outside;
mod seats;
mod stores;
pub(super) mod uses;
mod worked;
pub(super) use seats::{decks, home::bath};
pub(super) use stores::Hold;

/// One thing of the catalog: centred on the floor at height 0, front towards
/// -Y. Its size is the same in every style, so a plan fits all of them.
pub(super) struct Thing {
    pub name: &'static str,
    /// Width, depth and height in metres.
    pub size: [f64; 3],
    /// Boxes for collisions, one is enough for most. Small things have none.
    pub boxes: usize,
    make: fn(&mut Good),
}
impl Thing {
    fn build(&self, g: &mut Good) {
        let own = decks::instead(g.style, self.name).filter(|_| g.variant < decks::FORM);
        own.unwrap_or(self.make)(g);
    }
}
/// How many copies of a thing differ, in what they hold or how cloth falls.
pub(super) fn variants(name: &str) -> usize {
    match name {
        // As many again for the shelves of each kind of room.
        "shelf" => stores::COPIES,
        "hooks" => 3,
        "bed" | "bowl" | "book" => 3,
        "sack" | "hoard" | "sarcophagus" => 2,
        _ => outside::variants(name),
    }
}
pub(super) const THINGS: [Thing; 38] = [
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
    Thing {
        name: "rug",
        size: [1.7, 2.5, 0.022],
        boxes: 0,
        make: seats::home::rug,
    },
    Thing {
        name: "runner",
        size: [1.2, 3.6, 0.022],
        boxes: 0,
        make: seats::home::rug,
    },
    Thing {
        name: "counter",
        size: [1.6, 0.7, 1.05],
        boxes: 1,
        make: seats::home::counter,
    },
    Thing {
        name: "stove",
        size: [1.4, 0.8, 2.1],
        boxes: 3,
        make: seats::home::stove,
    },
    Thing {
        name: "wardrobe",
        size: [1.25, 0.6, 2.05],
        boxes: 1,
        make: seats::home::wardrobe,
    },
    Thing {
        name: "desk",
        size: [1.4, 0.7, 0.78],
        boxes: 2,
        make: seats::home::desk,
    },
    Thing {
        name: "stand",
        size: [0.5, 0.5, 0.6],
        boxes: 1,
        make: seats::home::stand,
    },
    Thing {
        name: "stool",
        size: [0.4, 0.4, 0.46],
        boxes: 1,
        make: seats::home::stool,
    },
    Thing {
        name: "lectern",
        size: [0.62, 0.52, 1.25],
        boxes: 1,
        make: seats::home::lectern,
    },
    Thing {
        name: "throne",
        size: [1.0, 0.9, 1.95],
        boxes: 2,
        make: seats::home::throne,
    },
    Thing {
        name: "rack",
        size: [1.4, 0.45, 1.85],
        boxes: 1,
        make: seats::home::rack,
    },
    Thing {
        name: "workbench",
        size: [1.8, 0.8, 1.7],
        boxes: 2,
        make: seats::home::workbench,
    },
    Thing {
        name: "anvil",
        size: [0.65, 0.58, 0.79],
        boxes: 1,
        make: seats::home::anvil,
    },
    Thing {
        name: "hoard",
        size: [1.5, 1.2, 0.46],
        boxes: 1,
        make: seats::home::hoard,
    },
    Thing {
        name: "campfire",
        size: [1.2, 1.2, 0.66],
        boxes: 1,
        make: seats::home::campfire,
    },
    Thing {
        name: "sack",
        size: [0.5, 0.44, 0.68],
        boxes: 1,
        make: seats::home::sack,
    },
    Thing {
        name: "plate",
        size: [0.24, 0.24, 0.026],
        boxes: 0,
        make: seats::home::plate,
    },
    Thing {
        name: "cup",
        size: [0.09, 0.074, 0.11],
        boxes: 0,
        make: seats::home::cup,
    },
    Thing {
        name: "bowl",
        size: [0.26, 0.26, 0.115],
        boxes: 0,
        make: seats::home::bowl,
    },
    Thing {
        name: "hooks",
        size: [1.5, 0.24, 0.7],
        boxes: 0,
        make: seats::home::hooks,
    },
    Thing {
        name: "book",
        size: [0.2, 0.27, 0.11],
        boxes: 0,
        make: seats::home::book,
    },
    Thing {
        name: "sarcophagus",
        size: [1.1, 2.3, 0.98],
        boxes: 1,
        make: seats::home::tombs::sarcophagus,
    },
    Thing {
        name: "altar",
        size: [1.8, 0.85, 1.],
        boxes: 1,
        make: seats::home::tombs::altar,
    },
    Thing {
        name: "brazier",
        size: [0.68, 0.68, 1.36],
        boxes: 1,
        make: seats::home::tombs::brazier,
    },
    Thing {
        name: "cage",
        size: [2.3, 2., 2.25],
        boxes: 6,
        make: seats::home::tombs::cage,
    },
    Thing {
        name: "door",
        size: [1.05, 0.12, 2.15],
        boxes: 0,
        make: doors::door,
    },
];
pub(super) fn find(kind: &str) -> Option<&'static Thing> {
    let all = THINGS.iter().chain(&outside::YARD);
    all.into_iter().find(|t| t.name == kind)
}

/// A copy of a thing. High numbers are the forms of a station, and the things
/// of a bath are only here.
pub(super) fn shape(kind: &str, variant: usize) -> &'static Thing {
    let forms = decks::FORMS.iter().chain(&bath::FORMS);
    let forms = forms.filter(|(n, _)| *n == variant);
    let own = forms.map(|(_, t)| t).find(|t| t.name == kind);
    own.unwrap_or_else(|| find(kind).unwrap())
}

/// Colours of the things in one style. `Wood` has its grain upright, `Board`
/// is the same along X. `Frame` is the second, contrasting material.
struct Look {
    style: &'static str,
    prefix: &'static str,
    materials: [(&'static str, &'static str); 6],
}
/// Wood with growth rings that follow each body, and traces of use.
macro_rules! grown {
    ($color:literal, $contrast:literal, $axis:literal) => {
        concat!(
            "{\"color\":\"",
            $color,
            "\",\"roughness\":0.7,\"smooth\":30,\"detail\":{\"pattern\":\"wood\",\"contrast\":",
            $contrast,
            ",\"bump\":0.14,\"axis\":",
            $axis,
            ",\"age\":{\"edges\":0.25,\"dirt\":0.2}}}"
        )
    };
}
/// The newer pattern with growth rings.
macro_rules! grain {
    ($color:literal, $axis:literal) => {
        concat!(
            "{\"color\":\"",
            $color,
            "\",\"roughness\":0.62,\"smooth\":30,\"detail\":{\"pattern\":\"wood\",\"axis\":",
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
            ("Wood", "8a6342 detail=wood edges=.3 dirt=.2"),
            ("Board", "8a6342 detail=wood edges=.3 dirt=.2"),
            ("Frame", "654529 detail=wood edges=.3 dirt=.2"),
            ("Metal", "78746f detail=metal rust=.2"),
            ("Cloth", "8a7a5c detail=weave"),
            ("Glow", "ffc466 glow=5,2.2,.45 rough=.4"),
        ],
    },
    Look {
        style: "castle",
        prefix: "ThCastleGood",
        materials: [
            ("Wood", "84603f detail=wood age=.3"),
            ("Board", "84603f detail=wood age=.3"),
            ("Frame", "6e4c31 detail=wood age=.3"),
            ("Metal", "78746f detail=metal rust=.2"),
            ("Cloth", "7d1f22 detail=weave"),
            ("Glow", "ffc466 glow=5,2.1,.42 rough=.4"),
        ],
    },
    Look {
        style: "temple",
        prefix: "ThTempleGood",
        materials: [
            ("Wood", grain!("7b4e33", "[0,0,1]")),
            ("Board", grain!("7b4e33", "[1,0,0]")),
            (
                "Frame",
                "eee7d9 detail=marble contrast=.3 rough=.42 smooth=34",
            ),
            ("Metal", "d3a14a detail=metal bump=.2 edges=.3 rough=.32"),
            ("Cloth", "6d2f4e detail=weave"),
            ("Glow", "ffcf80 glow=5,2.5,.7 rough=.4"),
        ],
    },
    Look {
        style: "industrial",
        prefix: "ThIndustrialGood",
        materials: [
            ("Wood", "8c6a47 detail=wood age=.35"),
            ("Board", "8c6a47 detail=wood age=.35"),
            (
                "Frame",
                "486066 detail=metal age=.4 rough=.44 metal=.4 smooth=24",
            ),
            ("Metal", "b9bec0 detail=metal age=.25 rough=.36 metal=.45"),
            ("Cloth", "5c6148 detail=weave dirt=.2"),
            ("Glow", "ffe3b0 glow=6,4.4,2.6 rough=.4"),
        ],
    },
    Look {
        style: "timber",
        prefix: "ThTimberGood",
        materials: [
            ("Wood", grown!("9a7450", "0.45", "[0,0,1]")),
            ("Board", grown!("9a7450", "0.45", "[1,0,0]")),
            ("Frame", grown!("5a3f29", "0.45", "[0,0,1]")),
            ("Metal", "4c4946 detail=metal metal=.7 rough=.5 rust=.2"),
            ("Cloth", "a8553a detail=weave rough=.94"),
            ("Glow", "ffc466 glow=5,2.3,.5 rough=.4"),
        ],
    },
    Look {
        style: "elven",
        prefix: "ThElvenGood",
        materials: [
            ("Wood", grown!("b7a98c", "0.3", "[0,0,1]")),
            ("Board", grown!("b7a98c", "0.3", "[1,0,0]")),
            (
                "Frame",
                "ccccc1 detail=marble contrast=.25 rough=.5 smooth=50",
            ),
            (
                "Metal",
                "d6c48c detail=metal bump=.2 rough=.34 metal=.85 smooth=40",
            ),
            ("Cloth", "6f8f86 detail=weave rough=.8"),
            ("Glow", "ffe0a0 glow=1.8,1.35,.45 rough=.4"),
        ],
    },
    Look {
        style: "dwarven",
        prefix: "ThDwarvenGood",
        materials: [
            ("Wood", "4f3524 detail=wood age=.3 smooth=30"),
            ("Board", "4f3524 detail=wood age=.3 smooth=30"),
            ("Frame", "56616e detail=hewn edges=.45 dirt=.3 smooth=20"),
            ("Metal", "b9803f detail=metal metal=.75 age=.35 smooth=24"),
            ("Cloth", "4a3a55 detail=weave"),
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
            ("Wood", grain!("6b4027", "[0,0,1]")),
            ("Board", grain!("6b4027", "[1,0,0]")),
            (
                "Frame",
                "f1e3c8 detail=marble contrast=.2 rough=.6 smooth=34",
            ),
            ("Metal", "c99a48 detail=metal edges=.4 rough=.34 smooth=30"),
            ("Cloth", "a5352c detail=weave"),
            ("Glow", "ffb866 glow=1.9,.86,.24 rough=.5"),
        ],
    },
    Look {
        style: "station",
        prefix: "ThStationGood",
        materials: [
            (
                "Wood",
                "dcd9d0 detail=plain edges=.25 dirt=.15 rough=.46 smooth=24",
            ),
            (
                "Board",
                "8d9396 detail=plain edges=.25 dirt=.15 rough=.5 metal=.1 smooth=24",
            ),
            (
                "Frame",
                "2c3136 detail=plain edges=.25 rough=.62 metal=.1 smooth=24",
            ),
            (
                "Metal",
                "aeb3b7 detail=metal bump=.2 rough=.32 metal=.45 smooth=40",
            ),
            ("Cloth", "4d6170 detail=weave"),
            ("Glow", "dcecff glow=1.6,2.05,2.4 rough=.4"),
        ],
    },
    Look {
        style: "nordic",
        prefix: "ThNordicGood",
        materials: [
            ("Wood", grown!("74573a", "0.45", "[0,0,1]")),
            ("Board", grown!("74573a", "0.45", "[1,0,0]")),
            ("Frame", grown!("3e2c20", "0.45", "[0,0,1]")),
            (
                "Metal",
                "454240 detail=metal metal=.6 rough=.52 rust=.2 smooth=40",
            ),
            ("Cloth", "3b5262 detail=weave rough=.93"),
            ("Glow", "ffb04a glow=3.6,1.35,.2 rough=.5"),
        ],
    },
    Look {
        style: "underworld",
        prefix: "ThUnderworldGood",
        materials: [
            ("Wood", "2b2631 detail=hewn edges=.35 smooth=20"),
            (
                "Board",
                "484355 detail=hewn cracks=.4 edges=.35 dirt=.3 smooth=16",
            ),
            (
                "Frame",
                "cdbea8 detail=hewn contrast=.4 bump=.25 cracks=.35 dirt=.45 smooth=30",
            ),
            ("Metal", "524d4a detail=metal metal=.6 rust=.45"),
            ("Cloth", "5e1a2a detail=weave"),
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
    let forms = decks::FORMS.iter().filter(|_| style == "station");
    let usual = THINGS.iter().chain(&outside::YARD).map(|t| (0, t));
    let forms = forms.chain(&bath::FORMS);
    for (variant, thing) in usual.chain(forms.map(|(n, t)| (*n, t))) {
        let mut g = Good::new(look, thing, Quality::Hero, variant);
        thing.build(&mut g);
        for (name, s) in g.own.into_iter().filter(|m| !m.0.starts_with(COMMON)) {
            let role = name.strip_prefix(look.prefix).unwrap_or(&name).to_owned();
            let line = declare(&role, &s);
            all.insert(role, line);
        }
    }
    all.into_iter().collect()
}
/// Prefix of the materials of a style, if furniture has it.
pub(super) fn prefix(style: &str) -> Option<&'static str> {
    LOOKS.iter().find(|l| l.style == style).map(|l| l.prefix)
}
fn declare(name: &str, settings: &str) -> String {
    let cmd = if settings.starts_with('{') {
        "material"
    } else {
        "mat"
    };
    format!("{cmd} {name} {settings}")
}

/// Materials that look the same in every style, such as steel and bread.
const COMMON: &str = "ThGood";

/// A model with collision boxes has 256 parts at most.
const PARTS: usize = 240;

/// A scene holds 256 materials. From here on furniture uses shades that are
/// already there.
const ENOUGH: usize = 205;

/// The material of furniture that comes closest to these settings. `strict`
/// asks for the same pattern in the same direction.
fn alike<'a>(all: &'a [(String, String)], settings: &str, strict: bool) -> Option<&'a str> {
    // Settings are words of a `mat` line or the JSON of a `material` line.
    let word = |s: &str, [key, json]: [&str; 2]| {
        if s.starts_with('{') {
            let rest = s.split_once(&format!("\"{json}\":"))?.1;
            let end = if rest.starts_with('[') { "]" } else { ",}" };
            Some(
                rest.split(|c| end.contains(c))
                    .next()?
                    .replace(['"', '['], ""),
            )
        } else if key == "color" {
            s.split(' ').next().map(str::to_owned)
        } else {
            let word = s.split(' ').find_map(|w| w.strip_prefix(key));
            Some(word?.replace(['=', '[', ']'], ""))
        }
    };
    let color = |s: &str| {
        let v = u32::from_str_radix(&word(s, ["color", "color"])?, 16).ok()?;
        Some([16, 8, 0].map(|i| f64::from(v >> i & 255)))
    };
    let same = |s: &str| {
        let look = [["detail", "pattern"], ["direction", "axis"]];
        // Water stays water.
        let kind = [
            ["glow", "emission"],
            ["metal", "metal"],
            ["transmission", "transmission"],
        ];
        (!strict || look.iter().all(|k| word(s, *k) == word(settings, *k)))
            && kind
                .iter()
                .all(|k| word(s, *k).is_some() == word(settings, *k).is_some())
    };
    let own = color(settings)?;
    let away = |s: &str| {
        let c = color(s)?;
        Some((0..3).map(|i| (c[i] - own[i]).powi(2)).sum::<f64>())
    };
    all.iter()
        .filter(|(_, s)| same(s))
        .filter_map(|(name, s)| Some((away(s)?, name)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.as_str())
}
/// Lines of a model with another material.
fn renamed(text: &str, from: &str, to: &str) -> String {
    text.split_inclusive([' ', '/', '\n', '='])
        .map(|word| {
            let name = word.trim_end_matches([' ', '/', '\n', '=']);
            if name == from {
                word.replacen(from, to, 1)
            } else {
                word.to_owned()
            }
        })
        .collect()
}

/// Contents of shelves that need no material for each style.
const SHARED: [(&str, &str, &str); 6] = [
    ("ShelfPaper", "Paper", PAPER),
    ("ShelfRed", "Red", RED),
    ("ShelfGreen", "Green", GREEN),
    ("ShelfBread", "Bread", BREAD),
    (
        "ShelfWicker",
        "Wicker",
        "b08a55 detail=fabric frequency=26 contrast=.5 bump=.25 rough=.85 smooth=24",
    ),
    (
        "ShelfGlass",
        "Glass",
        "3b7468 detail=stone frequency=3 contrast=.15 bump=.005 rough=.12 smooth=50",
    ),
];
const PAPER: &str = "d9cba8 detail=plain rough=.9 smooth=40";
const RED: &str = "6e2a20 detail=stone frequency=9 contrast=.3 bump=.04 rough=.62";
const GREEN: &str = "33483d detail=stone frequency=9 contrast=.3 bump=.04 rough=.62";
const BREAD: &str = "b77a3c detail=stone frequency=16 contrast=.35 bump=.08 rough=.86 smooth=60";

/// A thing under construction. The makers append lines of TheoScript.
pub(super) struct Good {
    name: &'static str,
    /// Name of the style, `stone` for plain country furniture.
    style: &'static str,
    prefix: &'static str,
    q: Quality,
    size: [f64; 3],
    variant: usize,
    /// Parts that may lie on the boards of a shelf, then those that do.
    load: usize,
    rng: Rng,
    text: String,
    /// Further materials of this thing: name and settings.
    own: Vec<(String, String)>,
}
impl Good {
    fn new(look: &Look, thing: &Thing, q: Quality, variant: usize) -> Self {
        Self {
            name: thing.name,
            style: look.style,
            prefix: look.prefix,
            q,
            size: thing.size,
            variant,
            load: PARTS,
            rng: Rng(seed(thing.name, 0x600d + variant as u32)),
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
        // Furnished rooms of many styles share what looks alike in all of them.
        if self.variant > 0 && self.style != "underworld" {
            if let Some((_, name, same)) = SHARED.iter().find(|m| m.0 == role) {
                return self.common(name, same);
            }
        }
        let name = self.mat(role);
        if !self.own.iter().any(|(n, _)| *n == name) {
            self.own
                .push((name.clone(), worked::worked(self.style, settings)));
        }
        name
    }
    /// A material that all styles share. A scene holds 256 of them.
    fn common(&mut self, role: &str, settings: &str) -> String {
        let name = format!("{COMMON}{role}");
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

/// The lines of a thing without points that nobody can see.
fn slim(text: &str, materials: &[(String, String)]) -> String {
    let smooth = |mat: &str| {
        let own = materials.iter().find(|m| m.0 == mat);
        own.map_or(40., |m| slim::smooth(&m.1))
    };
    let off = slim::NEAR;
    slim::Slim {
        off,
        smooth: &smooth,
    }
    .lines(text)
}

impl Area {
    /// `interactive`, or `interactive chests,seats` for only some things.
    pub(super) fn interactive(&mut self, w: &mut Words<'_>) -> Result<()> {
        if !self.wares.is_empty() || self.made.contains("prefab good") {
            return Err(error("put interactive before the first thing it is for"));
        }
        let names = uses::WORDS.map(|(n, _)| n);
        if !w.has() {
            self.usable.extend(names);
            return Ok(());
        }
        for name in w.next("things to use")?.split(',') {
            let Some(known) = names.iter().find(|n| **n == name) else {
                let why = format!("use interactive {}", names.join(","));
                return Err(error(why));
            };
            self.usable.insert(known);
        }
        Ok(())
    }
    /// Whether things of a kind can be used in this scene.
    pub(super) fn uses(&self, thing: &str) -> bool {
        let mut all = uses::WORDS.iter();
        all.any(|(word, list)| list.contains(&thing) && self.usable.contains(word))
    }
    /// Define `kind` as model `name`. Without `style` it follows the hall.
    pub(super) fn good(
        &mut self,
        name: &str,
        thing: &'static Thing,
        style: Option<&str>,
        options: &str,
        variant: usize,
    ) -> Result<()> {
        self.formed(name, thing, style, options, variant, &|g| thing.build(g))
    }
    /// The same with a drawing of its own, such as a door for one opening.
    pub(super) fn formed(
        &mut self,
        name: &str,
        thing: &'static Thing,
        style: Option<&str>,
        options: &str,
        variant: usize,
        make: &dyn Fn(&mut Good),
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
        self.known.things.insert(name.to_owned(), thing.name);
        let mut g = Good::new(look, thing, self.quality, variant);
        make(&mut g);
        if self.uses(thing.name) {
            uses::fit(&mut g, thing.name);
        }
        let mut all: Vec<_> = look
            .materials
            .iter()
            .map(|(role, s)| (g.mat(role), (*s).to_owned()))
            .collect();
        all.append(&mut g.own);
        if g.q != Quality::Blockout {
            g.text = slim(&g.text, &all);
        }
        for (mat, settings) in all {
            let used = g.text.split([' ', '/', '\n', '=']).any(|w| w == mat);
            let dyed = used && !mat.starts_with(COMMON);
            if dyed && self.dye(Group::Good, look.prefix, &mat, &declare(&mat, &settings))? {
                continue;
            }
            if used && !self.overrides.contains(&mat) && !self.made.contains(&format!("{mat} good"))
            {
                let part = !look.materials.iter().any(|(role, _)| g.mat(role) == mat);
                let many = self.paints.filter(|n| part && *n > ENOUGH);
                let like = many.and_then(|n| alike(&self.hues, &settings, n < ENOUGH + 15));
                if let Some(like) = like {
                    g.text = renamed(&g.text, &mat, like);
                    continue;
                }
                self.made.insert(format!("{mat} good"));
                self.emit(&declare(&mat, &settings))?;
                self.paints = self.paints.map(|n| n + 1);
                self.hues.push((mat, settings));
            }
        }
        let boxes = if thing.boxes == 0
            || options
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
