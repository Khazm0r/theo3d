//! Plants with real leaves: shrubs, trees, flowers, vegetables and crops.
//! Every leaf is a thin closed body of four triangles or a bent blade. All
//! leaves of one colour are one swarm, so a plant has a handful of parts.
//! Each kind draws its own simpler forms for the distance.
//!
//! A new kind needs a line in `SPECIES` and a function that grows it.
mod crops;
mod forest;
mod herbs;
mod kit;
mod shrubs;
pub(crate) mod soil;
mod trees;

use super::{Result, invalid, range};
use kit::Kit;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Season {
    #[default]
    Summer,
    Autumn,
    Winter,
}
impl Season {
    fn pick<T>(self, summer: T, autumn: T, winter: T) -> T {
        match self {
            Self::Summer => summer,
            Self::Autumn => autumn,
            Self::Winter => winter,
        }
    }
}

fn full() -> f64 {
    1.
}
/// One plant as a recipe. `form` names a kind of its species, `color` is that
/// of blossoms, berries or fruit.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plant {
    pub kind: String,
    pub height: f64,
    #[serde(default)]
    pub season: Season,
    /// Share of leaves and sides, below 1 for quick drafts.
    #[serde(default = "full")]
    pub detail: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// What the catalog knows about a kind.
pub(crate) struct Species {
    pub name: &'static str,
    pub height: f64,
    /// Forms to choose from. Without a choice the seed takes one, but no tree
    /// is `windswept` by itself.
    pub forms: &'static [&'static str],
    /// Models that a scattered group is made of.
    pub variants: usize,
    /// Metres from which on the simpler forms are drawn.
    pub reach: &'static [f64],
    /// Moves in the wind.
    sway: bool,
    /// Radius of the crown as a share of the height, 0 without a trunk to
    /// walk into.
    pub crown: f64,
    grow: fn(&mut Kit<'_>, f64),
}
macro_rules! kinds {
    ($($name:literal $height:literal $forms:expr, $variants:literal $reach:expr, $sway:literal $crown:literal $grow:path;)*) => {
        &[$(Species{name:$name,height:$height,forms:&$forms,variants:$variants,reach:&$reach,sway:$sway,crown:$crown,grow:$grow}),*]
    };
}
pub(crate) const SPECIES: &[Species] = kinds! {
    // Name, height, forms, variants, reach, wind, crown.
    "bush" 1.3 [], 4 [11., 32.], true 0. shrubs::bush;
    "berry_bush" 1.2 [], 4 [11., 32.], true 0. shrubs::berries;
    "flower_bush" 1.2 [], 4 [11., 32.], true 0. shrubs::flowers;
    "dry_shrub" 0.8 [], 4 [11., 32.], true 0. shrubs::dry;
    "fern" 0.7 [], 4 [8., 24.], true 0. herbs::fern;
    "flower" 0.45 ["tulip", "daisy", "poppy", "bellflower", "sunflower"], 6 [7., 20.], true 0. herbs::flower;
    "flower_bed" 0.45 [], 3 [11., 30.], true 0. herbs::bed;
    "mushroom" 0.18 ["brown", "red"], 4 [6., 18.], false 0. herbs::mushrooms;
    "reeds" 1.9 [], 4 [10., 30.], true 0. herbs::reeds;
    "cattail" 1.7 [], 4 [10., 30.], true 0. herbs::cattails;
    "ivy" 2.4 [], 3 [13., 38.], false 0. herbs::ivy;
    "cactus" 2.6 ["column", "barrel", "paddles"], 4 [18., 50.], false 0.2 shrubs::cactus;
    "palm" 7.5 [], 3 [32., 130.], true 0.4 trees::palm;
    "date_palm" 8.0 [], 3 [32., 130.], true 0.32 trees::date_palm;
    "birch" 9.0 [], 3 [32., 130.], true 0.3 trees::birch;
    "willow" 8.0 [], 3 [32., 130.], true 0.4 trees::willow;
    "spruce" 14.0 [], 4 [30., 110., 260.], true 0.22 forest::spruce;
    "scots_pine" 13.0 ["windswept"], 4 [30., 110., 260.], true 0.25 forest::pine;
    "oak_tree" 11.0 ["windswept"], 4 [30., 110., 260.], true 0.48 forest::oak;
    "beech" 13.0 [], 4 [30., 110., 260.], true 0.33 forest::beech;
    "linden" 12.0 [], 3 [30., 110., 260.], true 0.36 forest::linden;
    "dead_tree" 6.5 [], 3 [28., 75.], false 0.23 trees::dead;
    "stump" 0.55 [], 3 [12., 35.], false 1.3 trees::stump;
    "cabbage" 0.32 [], 4 [7., 20.], false 0. crops::cabbage;
    "pumpkin" 0.42 [], 4 [8., 24.], false 0. crops::pumpkin;
    "carrot" 0.36 [], 4 [6., 17.], true 0. crops::carrot;
    "tomato" 1.3 [], 4 [9., 26.], true 0. crops::tomato;
    "corn" 2.2 [], 4 [10., 30.], true 0. crops::corn;
    "wheat" 0.95 [], 4 [8., 24.], true 0. crops::wheat;
    "vine" 1.7 [], 4 [13., 36.], true 0. crops::vine;
};
pub(crate) fn species(name: &str) -> Option<&'static Species> {
    SPECIES.iter().find(|s| s.name == name)
}

/// A model and its materials, as documents.
pub(super) struct Grown {
    pub document: String,
    pub look: Value,
    pub trunk: Option<[f64; 2]>,
}

impl Plant {
    fn check(&self) -> Result<&'static Species> {
        let Some(s) = species(&self.kind) else {
            let all: Vec<_> = SPECIES.iter().map(|s| s.name).collect();
            return Err(invalid("kind", &format!("expected {}", all.join(", "))));
        };
        range("height", self.height, 0.3 * s.height, 3. * s.height)?;
        range("detail", self.detail, 0.2, 1.)?;
        if let Some(form) = &self.form {
            if !s.forms.contains(&form.as_str()) {
                let why = match s.forms {
                    [] => format!("{} has no other forms", s.name),
                    all => format!("expected {}", all.join(", ")),
                };
                return Err(invalid("form", &why));
            }
        }
        if let Some(c) = &self.color {
            if c.len() != 6 || !c.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid("color", "expected RRGGBB"));
            }
        }
        Ok(s)
    }
    /// The plant itself at level 0, simpler forms of it from 1 on.
    pub(super) fn grow(&self, seed: u32, level: usize) -> Result<Grown> {
        let s = self.check()?;
        let mut kit = Kit::new(self, seed, level, s.sway);
        (s.grow)(&mut kit, self.height);
        Ok(kit.finish(seed))
    }
    pub(super) fn info(&self, trunk: Option<[f64; 2]>) -> Value {
        let mut info = json!({"root":[0,0,0],"height":self.height,"plant":self.kind});
        if let Some([r, h]) = trunk {
            info["trunk"] = json!({"radius":r,"height":h});
        }
        info
    }
    pub(crate) fn distances(&self) -> Vec<f64> {
        // A tall one stays large on the screen for longer.
        let s = species(&self.kind);
        s.map_or(vec![20., 60.], |s| {
            let k = (self.height / s.height).max(0.5);
            s.reach
                .iter()
                .map(|d| (d * k * 10.).round() / 10.)
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{Make, Recipe};

    fn recipe(s: &Species, seed: u32, season: Season) -> Recipe {
        let make = Make::Plant(Plant {
            kind: s.name.into(),
            height: s.height,
            season,
            detail: 1.,
            form: None,
            color: None,
        });
        Recipe { v: 1, seed, make }
    }
    fn triangles(g: &Grown) -> usize {
        let model = crate::build_with_limit(&g.document, None, None).unwrap();
        model.0.scene.unwrap().size().triangles
    }

    /// Trees keep their distance by the crown in the list.
    #[test]
    fn the_list_knows_the_crowns() {
        let mut bad = vec![];
        for s in SPECIES.iter().filter(|s| s.crown > 0.) {
            let wide = |seed: u32| {
                let g = recipe(s, seed, Season::Summer).grow(2).unwrap().unwrap();
                let model = crate::build_with_limit(&g.document, None, None).unwrap();
                let b = model.0.scene.unwrap().bounds();
                let size = b.max - b.min;
                0.25 * (size.x + size.y) / s.height
            };
            let real = (1..7).map(wide).sum::<f64>() / 6.;
            if !(0.8..1.25).contains(&(s.crown / real)) {
                bad.push(format!("{} {real:.2}, not {}", s.name, s.crown));
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    /// The wind bends a tree without breaking its trunk.
    #[test]
    fn a_windswept_tree_leans_away_from_the_sea() {
        for name in ["oak_tree", "scots_pine"] {
            let s = species(name).unwrap();
            let mut r = recipe(s, 5, Season::Summer);
            let plain = triangles(&r.grow(0).unwrap().unwrap());
            let Make::Plant(p) = &mut r.make else {
                unreachable!()
            };
            p.form = Some("windswept".into());
            for level in 0..=s.reach.len() {
                let g = r.grow(level).unwrap().unwrap();
                let model = crate::build_with_limit(&g.document, None, None).unwrap();
                let b = model.0.scene.unwrap().bounds();
                assert!(-b.min.y > 1.4 * b.max.y, "{name} {level} {b:?}");
            }
            let bent = triangles(&r.grow(0).unwrap().unwrap());
            assert!(bent * 10 > plain * 9, "{name} {bent} of {plain}");
        }
    }

    /// Every kind builds in each season, keeps its budget and becomes much
    /// simpler with the distance.
    #[test]
    fn plants_are_valid_and_cheap() {
        let mut wrong = vec![];
        for s in SPECIES {
            let limit = match s.name {
                "bush" | "berry_bush" | "flower_bush" => 4000,
                "dry_shrub" | "cactus" | "stump" => 3000,
                "ivy" | "flower_bed" | "vine" => 4600,
                "palm" | "date_palm" | "birch" | "willow" => 26_000,
                "spruce" | "scots_pine" | "oak_tree" | "beech" | "linden" => 15_600,
                "dead_tree" => 9000,
                _ => 600,
            };
            for (seed, season) in [
                (1, Season::Summer),
                (2, Season::Summer),
                (3, Season::Autumn),
                (4, Season::Winter),
            ] {
                let r = recipe(s, seed, season);
                let levels = 0..=s.reach.len();
                let n = levels.map(|i| triangles(&r.grow(i).unwrap().unwrap()));
                let n: Vec<_> = n.collect();
                let what = format!("{} {seed} {n:?}", s.name);
                println!("{what}");
                if n[0] > limit
                    || n.windows(2).any(|w| w[1] >= w[0])
                    || n.contains(&0)
                    || n[2] > 460.max(n[0] / 4)
                    // Forests of thousands.
                    || n.len() == 4 && (n[1] > 3300 || n[2] > 640 || n[3] > 150)
                {
                    wrong.push(what);
                }
                let far = r.far().unwrap();
                assert_eq!(far.len(), s.reach.len());
                assert!(far.windows(2).all(|w| w[0].distance < w[1].distance));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
    #[test]
    fn same_seed_same_plant() {
        for s in SPECIES {
            let of = |seed| {
                let g = recipe(s, seed, Season::Summer).grow(0).unwrap().unwrap();
                (g.document, g.look.to_string())
            };
            assert_eq!(of(5), of(5));
            assert_ne!(of(5).0, of(6).0);
        }
    }
}
