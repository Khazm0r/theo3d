//! What names mean. The last word decides: `StoneWell` is a well and
//! `WellStone` is none. German puts words together, there the end counts:
//! `Steinbrunnen`. Words with a second meaning are left out, such as `boot`.

/// Kinds of a `site`.
pub(crate) const SITES: [&str; 8] = [
    "graveyard",
    "garden",
    "market",
    "farm",
    "harbour",
    "camp",
    "forest",
    "yard",
];
/// Everything that `fits` takes.
pub(crate) const PLACES: [&str; 30] = [
    "anywhere",
    "inside",
    "outside",
    "tavern",
    "kitchen",
    "bedroom",
    "dormitory",
    "dining",
    "living",
    "study",
    "library",
    "store",
    "treasury",
    "throne",
    "guard",
    "workshop",
    "bath",
    "church",
    "crypt",
    "barn",
    "greenhouse",
    "cave",
    "graveyard",
    "garden",
    "market",
    "farm",
    "harbour",
    "camp",
    "forest",
    "yard",
];

/// A kind of thing and the places where nobody expects it.
pub(super) struct Rule {
    pub name: &'static str,
    /// Its last word, or the last two joined.
    words: &'static [&'static str],
    /// Only as the whole name.
    alone: &'static [&'static str],
    /// Ends of German compounds.
    ends: &'static [&'static str],
    /// Not together with these.
    not: &'static [&'static str],
    /// Groups of rooms and sites where it is odd.
    odd: &'static [&'static [&'static str]],
    /// It is also odd under the open sky, except at these sites.
    pub open: Option<&'static [&'static str]>,
    /// Better places, the best one first.
    pub better: &'static [&'static str],
    pub burns: bool,
    /// Lower ones are something else.
    pub high: f64,
}
impl Rule {
    pub fn odd_in(&self, kind: &str) -> bool {
        self.odd.iter().any(|group| group.contains(&kind))
    }
}
const NONE: Rule = Rule {
    name: "",
    words: &[],
    alone: &[],
    ends: &[],
    not: &[],
    odd: &[],
    open: None,
    better: &["outside"],
    burns: false,
    high: 0.,
};
/// Rooms for people in three groups.
const REST: &[&str] = &["bedroom", "dormitory", "library", "study"];
const DAILY: &[&str] = &["living", "dining", "kitchen", "tavern", "bath"];
const GRAND: &[&str] = &["treasury", "throne", "guard"];

pub(super) const GRAVE: &str = "a grave";
pub(super) const WELL: &str = "a well";
pub(super) const FIRE: &str = "an open fire";
/// Catalog things that people use from the front.
pub(super) const FRONTS: [&str; 6] = ["shelf", "wardrobe", "chest", "stove", "hooks", "throne"];

/// The first one that knows a name counts.
const RULES: [Rule; 26] = [
    Rule {
        name: GRAVE,
        words: &["grave", "gravestone", "tombstone", "headstone", "graves"],
        alone: &["grab"],
        ends: &["grabstein", "grabsteine", "grabkreuz", "grabplatte"],
        odd: &[
            REST,
            DAILY,
            GRAND,
            &[
                "store",
                "workshop",
                "barn",
                "greenhouse",
                "market",
                "harbour",
            ],
        ],
        better: &["graveyard", "outside"],
        ..NONE
    },
    Rule {
        name: "a fountain",
        words: &["fountain"],
        ends: &["springbrunnen", "zierbrunnen"],
        not: &["drinking", "chocolate"],
        odd: &[REST, &["kitchen", "store", "workshop", "guard", "barn"]],
        better: &["garden", "market", "yard", "outside"],
        ..NONE
    },
    Rule {
        name: WELL,
        words: &["well", "waterwell"],
        ends: &["brunnen"],
        not: &["ink", "stair", "stairs", "light", "fare"],
        odd: &[
            REST,
            &[
                "living",
                "dining",
                "tavern",
                "treasury",
                "throne",
                "graveyard",
            ],
        ],
        better: &["yard", "farm", "market", "garden", "outside"],
        ..NONE
    },
    Rule {
        name: "a tree",
        words: &["tree"],
        alone: &[
            "oak", "fir", "pine", "birch", "spruce", "tanne", "fichte", "birke",
        ],
        ends: &["baum", "baeume"],
        not: &[
            "christmas",
            "xmas",
            "family",
            "shoe",
            "coat",
            "hat",
            "skill",
            "palm",
            "bonsai",
            "cat",
            "weihnachts",
            "christ",
            "stamm",
            "kleider",
            "schuh",
            "kratz",
            "schlag",
            "hebe",
        ],
        odd: &[
            REST,
            &[
                "living", "kitchen", "tavern", "store", "workshop", "treasury", "guard", "bath",
            ],
        ],
        better: &["garden", "forest", "yard", "outside"],
        high: 1.5,
        ..NONE
    },
    Rule {
        name: "a cart",
        words: &["cart", "wagon", "carriage", "oxcart", "haycart"],
        ends: &[
            "planwagen",
            "heuwagen",
            "leiterwagen",
            "pferdewagen",
            "karren",
            "kutsche",
        ],
        not: &["tea", "bar", "book", "serving", "tool", "mine"],
        odd: &[REST, DAILY, GRAND],
        better: &["farm", "barn", "yard", "market", "outside"],
        burns: true,
        ..NONE
    },
    Rule {
        name: "a boat",
        words: &["boat", "rowboat", "sailboat", "canoe"],
        ends: &["ruderboot", "segelboot", "fischerboot", "fischerkahn"],
        not: &["gravy", "sauce", "house"],
        odd: &[REST, DAILY, GRAND],
        better: &["harbour", "outside"],
        high: 0.3,
        ..NONE
    },
    Rule {
        name: FIRE,
        words: &["campfire", "bonfire", "firepit"],
        ends: &["lagerfeuer"],
        odd: &[REST, &["store", "treasury", "bath", "church", "barn"]],
        better: &["camp", "outside"],
        ..NONE
    },
    Rule {
        name: "a gallows",
        words: &["gallows"],
        ends: &["galgen"],
        odd: &[REST, DAILY, &["treasury", "throne", "store", "garden"]],
        better: &["yard", "market", "outside"],
        high: 1.5,
        ..NONE
    },
    Rule {
        name: "a pillory",
        words: &["pillory"],
        ends: &["pranger"],
        odd: &[REST, DAILY, &["treasury"]],
        better: &["market", "yard", "outside"],
        ..NONE
    },
    Rule {
        name: "a market stall",
        words: &["marketstall", "marketstand", "fruitstall"],
        ends: &["marktstand", "marktbude"],
        odd: &[
            REST,
            GRAND,
            &["living", "dining", "kitchen", "bath", "graveyard"],
        ],
        better: &["market", "outside"],
        burns: true,
        ..NONE
    },
    Rule {
        name: "a haystack",
        words: &["haystack", "haybale", "strawbale", "hayrick"],
        ends: &["heuhaufen", "heuballen", "strohballen"],
        odd: &[
            DAILY,
            &[
                "bedroom",
                "study",
                "library",
                "treasury",
                "throne",
                "graveyard",
            ],
        ],
        better: &["farm", "barn", "outside"],
        burns: true,
        ..NONE
    },
    Rule {
        name: "a plough",
        words: &["plough", "plow"],
        ends: &["pflug"],
        odd: &[REST, DAILY, GRAND],
        better: &["farm", "barn", "outside"],
        ..NONE
    },
    Rule {
        name: "a beehive",
        words: &["beehive"],
        ends: &["bienenstock", "bienenkorb"],
        odd: &[REST, DAILY, GRAND],
        better: &["garden", "farm", "outside"],
        burns: true,
        ..NONE
    },
    Rule {
        name: "a tent",
        words: &["tent"],
        ends: &["zelt"],
        odd: &[REST, DAILY, &["treasury", "throne"]],
        better: &["camp", "outside"],
        burns: true,
        high: 1.,
        ..NONE
    },
    Rule {
        name: "a fence",
        words: &["fence", "picketfence"],
        ends: &["zaun"],
        odd: &[REST, DAILY, GRAND],
        better: &["garden", "farm", "yard", "outside"],
        ..NONE
    },
    Rule {
        name: "a bed",
        words: &["bed", "bunkbed", "fourposter"],
        alone: &["bett"],
        ends: &["himmelbett", "doppelbett", "hochbett", "etagenbett"],
        not: &[
            "flower",
            "river",
            "stream",
            "brook",
            "garden",
            "seed",
            "herb",
            "plant",
            "vegetable",
            "rose",
            "moss",
            "leaf",
            "straw",
            "rock",
            "stone",
            "gravel",
            "sand",
            "raised",
            "cart",
            "wagon",
            "truck",
            "lake",
            "sea",
            "coral",
            "road",
        ],
        open: Some(&["camp", "market", "garden", "farm"]),
        better: &["bedroom", "dormitory", "inside"],
        burns: true,
        high: 0.5,
        ..NONE
    },
    Rule {
        name: "a wardrobe",
        words: &["wardrobe"],
        alone: &["schrank"],
        ends: &["kleiderschrank", "buecherschrank"],
        open: Some(&["camp", "market"]),
        better: &["bedroom", "dormitory", "inside"],
        burns: true,
        high: 1.,
        ..NONE
    },
    Rule {
        name: "a shelf",
        words: &["shelf", "bookshelf", "bookcase"],
        alone: &["regal"],
        ends: &["buecherregal", "wandregal"],
        not: &["rock", "ice", "cliff", "stone", "sea", "mushroom", "snow"],
        open: Some(&["camp", "market", "yard", "farm", "harbour"]),
        better: &["library", "study", "store", "inside"],
        burns: true,
        high: 0.8,
        ..NONE
    },
    Rule {
        name: "a desk",
        words: &["desk", "writingdesk"],
        ends: &["schreibtisch", "schreibpult"],
        open: Some(&["camp", "market"]),
        better: &["study", "library", "inside"],
        burns: true,
        ..NONE
    },
    Rule {
        name: "a throne",
        words: &["throne"],
        alone: &["thron"],
        ends: &["koenigsthron"],
        open: Some(&["camp"]),
        better: &["throne", "inside"],
        high: 0.8,
        ..NONE
    },
    Rule {
        name: "a stove",
        words: &["stove"],
        ends: &["kachelofen", "kuechenofen", "kuechenherd"],
        not: &["camp", "camping"],
        open: Some(&["camp", "market"]),
        better: &["kitchen", "inside"],
        high: 0.6,
        ..NONE
    },
    Rule {
        name: "a bathtub",
        words: &["tub", "bathtub"],
        ends: &["badewanne", "badezuber"],
        not: &["plant", "flower", "wash", "hot", "rain", "water"],
        open: Some(&["camp"]),
        better: &["bath", "inside"],
        high: 0.35,
        ..NONE
    },
    Rule {
        name: "an anvil",
        words: &["anvil"],
        ends: &["amboss"],
        odd: &[REST, DAILY, &["church"]],
        better: &["workshop", "yard"],
        ..NONE
    },
    Rule {
        name: "a forge",
        words: &["forge"],
        ends: &["schmiedeofen", "schmiedefeuer"],
        odd: &[REST, DAILY, &["treasury", "church"]],
        better: &["workshop", "yard"],
        ..NONE
    },
    Rule {
        name: "a toilet",
        words: &["toilet", "latrine"],
        ends: &["toilette", "plumpsklo"],
        odd: &[&[
            "dining", "living", "kitchen", "tavern", "study", "library", "store", "treasury",
            "throne", "workshop", "church", "market",
        ]],
        better: &["bath"],
        ..NONE
    },
    // Only for the fire beside it.
    Rule {
        name: "a curtain",
        words: &["curtain", "curtains"],
        ends: &["vorhang"],
        burns: true,
        ..NONE
    },
];

/// Names of rooms: words, and ends of German compounds. The first hit counts.
type Room = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);
const ROOMS: [Room; 25] = [
    (
        "greenhouse",
        &[
            "greenhouse",
            "orangery",
            "conservatory",
            "hydroponics",
            "hydro",
        ],
        &["gewaechshaus", "wintergarten", "orangerie"],
    ),
    (
        "graveyard",
        &["graveyard", "cemetery", "churchyard"],
        &["friedhof", "kirchhof", "gottesacker"],
    ),
    (
        "bedroom",
        &["bedroom", "bedchamber"],
        &[
            "schlafzimmer",
            "schlafkammer",
            "schlafgemach",
            "kinderzimmer",
        ],
    ),
    (
        "dormitory",
        &["dormitory", "dorm", "barracks", "bunkroom"],
        &["schlafsaal"],
    ),
    (
        "living",
        &["livingroom", "parlour", "parlor", "lounge"],
        &["wohnzimmer", "wohnraum", "wohnstube"],
    ),
    (
        "dining",
        &["dining", "diningroom", "refectory", "canteen"],
        &["speisesaal", "esszimmer", "speisezimmer", "refektorium"],
    ),
    (
        "kitchen",
        &["kitchen", "scullery", "bakery", "galley"],
        &["kueche", "backstube"],
    ),
    (
        "tavern",
        &["tavern", "taproom", "pub"],
        &["schankraum", "gaststube", "schankstube", "wirtsstube"],
    ),
    (
        "library",
        &["library", "archive"],
        &["bibliothek", "buecherei", "archiv"],
    ),
    (
        "study",
        &["study", "office", "scriptorium"],
        &["arbeitszimmer", "studierzimmer", "buero", "schreibstube"],
    ),
    (
        "store",
        &[
            "store",
            "storage",
            "storeroom",
            "pantry",
            "larder",
            "cellar",
            "basement",
            "warehouse",
        ],
        &[
            "lager",
            "lagerraum",
            "vorratskammer",
            "speisekammer",
            "keller",
            "abstellraum",
        ],
    ),
    ("treasury", &["treasury", "strongroom"], &["schatzkammer"]),
    (
        "throne",
        &["throne", "throneroom"],
        &["thronsaal", "thronraum"],
    ),
    (
        "guard",
        &["guardroom", "guardhouse", "armoury", "armory"],
        &["wachstube", "wachraum", "waffenkammer"],
    ),
    (
        "workshop",
        &["workshop", "smithy", "forge"],
        &["werkstatt", "schmiede"],
    ),
    (
        "bath",
        &["bath", "bathroom", "washroom", "bathhouse"],
        &["badezimmer", "badehaus", "waschraum", "therme"],
    ),
    (
        "church",
        &["church", "chapel", "cathedral", "nave", "shrine", "temple"],
        &["kirche", "kapelle", "kathedrale", "tempel"],
    ),
    (
        "crypt",
        &[
            "crypt",
            "tomb",
            "mausoleum",
            "catacomb",
            "catacombs",
            "ossuary",
        ],
        &["krypta", "gruft", "grabkammer", "katakombe", "katakomben"],
    ),
    (
        "barn",
        &["barn", "stable", "stables", "shed", "coachhouse"],
        &["scheune", "pferdestall", "kuhstall", "viehstall", "remise"],
    ),
    ("market", &["market", "marketplace"], &["marktplatz"]),
    ("camp", &["camp", "campsite"], &["zeltplatz", "lagerplatz"]),
    ("harbour", &["harbour", "harbor"], &["hafen"]),
    ("farm", &["farmyard", "farm"], &["bauernhof"]),
    ("garden", &["garden", "gardens", "orchard"], &["garten"]),
    (
        "yard",
        &["yard", "courtyard", "terrace", "balcony", "patio"],
        &[
            "innenhof",
            "hinterhof",
            "burghof",
            "vorhof",
            "terrasse",
            "balkon",
        ],
    ),
];

/// A picture or toy of something is not the thing.
const PICTURES: [&str; 14] = [
    "toy",
    "model",
    "mini",
    "miniature",
    "tiny",
    "painted",
    "painting",
    "picture",
    "paper",
    "sign",
    "relief",
    "carved",
    "spielzeug",
    "modell",
];
/// Words at the end that only tell copies apart.
const TAILS: [&str; 16] = [
    "big", "small", "large", "old", "new", "left", "right", "front", "rear", "broken", "gross",
    "klein", "alt", "neu", "links", "rechts",
];

/// Words of a name in small letters, without numbers and `Left`.
fn split(name: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    let mut before = ' ';
    for c in name.chars() {
        if c.is_ascii_alphabetic() {
            let next = !before.is_ascii_alphabetic() || before.is_lowercase() && c.is_uppercase();
            if next || all.is_empty() {
                all.push(String::new());
            }
            if let Some(word) = all.last_mut() {
                word.push(c.to_ascii_lowercase());
            }
        }
        before = c;
    }
    while all.len() > 1
        && all
            .last()
            .is_some_and(|w| w.len() == 1 || TAILS.contains(&&w[..]))
    {
        all.pop();
    }
    all
}

/// The rule for a thing with this name.
pub(super) fn rule(name: &str) -> Option<&'static Rule> {
    let words = split(name);
    let (last, front) = words.split_last()?;
    let pair = front.last().map(|w| format!("{w}{last}"));
    let both = || [Some(last), pair.as_ref()].into_iter().flatten();
    if words.iter().any(|w| PICTURES.contains(&&w[..])) {
        return None;
    }
    let rule = RULES.iter().find(|r| {
        both().any(|w| r.words.contains(&&w[..]) || r.ends.iter().any(|e| w.ends_with(e)))
            || front.is_empty() && r.alone.contains(&&last[..])
    })?;
    let other = front.iter().any(|w| rule.not.contains(&&w[..]))
        || rule.ends.iter().any(|e| {
            let mut starts = both().filter_map(|w| w.strip_suffix(e));
            starts.any(|s| rule.not.iter().any(|n| s.ends_with(n)))
        });
    (!other).then_some(rule)
}

/// What the name of a room says, the last word first.
pub(super) fn room(name: &str) -> Option<&'static str> {
    let words = split(name);
    // `Hof` and `Bad` are short ends of many other words.
    let short = |w: &str| match w {
        "hof" => Some("yard"),
        "bad" => Some("bath"),
        _ => None,
    };
    let known = |w: &str| {
        let hit = |r: &&Room| r.1.contains(&w) || r.2.iter().any(|e| w.ends_with(e));
        ROOMS.iter().find(hit).map(|r| r.0).or_else(|| short(w))
    };
    (0..words.len()).rev().find_map(|i| {
        let pair = i
            .checked_sub(1)
            .map(|k| format!("{}{}", words[k], words[i]));
        pair.and_then(|p| known(&p)).or_else(|| known(&words[i]))
    })
}

/// A kind of room or site in a sentence.
pub(super) fn title(kind: &str) -> String {
    match kind {
        "dining" | "living" | "throne" | "guard" => format!("{kind} room"),
        "store" => "store room".into(),
        _ => kind.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_of_a_name_decides() {
        let is = |name: &str| rule(name).map_or("", |r| r.name);
        for (name, thing) in [
            ("StoneWell", "a well"),
            ("Well_2", "a well"),
            ("WELL", "a well"),
            ("Steinbrunnen", "a well"),
            ("AlterSteinBrunnenB", "a well"),
            ("Springbrunnen", "a fountain"),
            ("Grave_Stone", "a grave"),
            ("GravestoneLeft", "a grave"),
            ("Grabstein3", "a grave"),
            ("Apfelbaum", "a tree"),
            ("Oak", "a tree"),
            ("Hay-Bale", "a haystack"),
            ("CampFire", "an open fire"),
            ("Thron", "a throne"),
            ("bed", "a bed"),
        ] {
            assert_eq!(is(name), thing, "{name}");
        }
        for name in [
            "WellStone",
            "Inkwell",
            "InkWell",
            "Stairwell",
            "Boot",
            "RidingBoot",
            "FlowerBed",
            "Flussbett",
            "RockShelf",
            "ToyBoat",
            "TischEiche",
            "ChristmasTree",
            "Weihnachtsbaum",
            "Schlagbaum",
            "BedFrame",
            "Herd",
            "Stall",
            "TreeTrunk",
            "Wellness",
            "",
            "7",
        ] {
            assert_eq!(is(name), "", "{name}");
        }
    }

    #[test]
    fn names_of_rooms_are_read_in_two_languages() {
        for (name, kind) in [
            ("Bedroom", Some("bedroom")),
            ("Throne_Room", Some("throne")),
            ("KitchenUpper", Some("kitchen")),
            ("Schlafzimmer2", Some("bedroom")),
            ("Schlosskueche", Some("kitchen")),
            ("Wintergarten", Some("greenhouse")),
            ("Friedhof", Some("graveyard")),
            ("Hof", Some("yard")),
            ("Bahnhof", None),
            ("Badlands", None),
            ("Side", None),
            ("R12", None),
        ] {
            assert_eq!(room(name), kind, "{name}");
        }
    }

    #[test]
    fn rules_only_name_known_places() {
        for r in &RULES {
            let open = r.open.unwrap_or_default();
            for place in r.odd.iter().copied().flatten().chain(open).chain(r.better) {
                assert!(PLACES.contains(place), "{}: {place}", r.name);
            }
            assert!(r.better.iter().all(|b| !r.odd_in(b)), "{}", r.name);
        }
        for (kind, ..) in &ROOMS {
            assert!(PLACES.contains(kind), "{kind}");
        }
        assert!(SITES.iter().all(|s| PLACES.contains(s)));
    }
}
