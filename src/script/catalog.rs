//! Area shorthand lowers to ordinary TheoScript, before the existing checked
//! compiler. No imports, script-side paths, network or platform detection.
mod barriers;
mod deep;
mod furnish;
pub(super) use furnish::Memory;
mod goods;
mod hills;
mod lands;
mod pieces;
mod places;
mod plots;
mod rehearse;
mod slim;
mod spaces;
mod styles;
mod village;
mod waters;
pub(super) use styles::own::{Own, Styles, builtin, scan};

use super::{Diagnostic, Result, compile::ASSETS, error, words::*};
use crate::generate::plants::{Species, species};
use crate::world::check::fit::Known;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use theo_geom::Vec3;

pub(super) struct Source<'a> {
    pub text: Cow<'a, str>,
    pub(super) origins: Vec<u32>,
    pub linked: bool,
    pub quality: &'static str,
    /// Own styles this script defines or takes from a library.
    pub styles: Styles,
    /// Free insides of halls, caves and canyons.
    pub spaces: Vec<crate::world::Zone>,
    /// First and last line of every space and building.
    pub frames: Vec<[usize; 2]>,
    /// What rooms and models are, for the check of the scene.
    pub known: Known,
    /// The script with its villages written out, if it has any, and what
    /// became of them.
    pub stage: Option<(String, serde_json::Value)>,
    /// Models that were lowered while rooms were furnished.
    pub made: super::compile::Templates,
}

impl Source<'_> {
    pub fn line(&self, index: usize) -> usize {
        self.origins.get(index).map_or(index + 1, |n| *n as usize)
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
enum Quality {
    Blockout,
    Standard,
    #[default]
    Hero,
}
impl Quality {
    fn pick<T>(self, a: T, b: T, c: T) -> T {
        match self {
            Self::Blockout => a,
            Self::Standard => b,
            Self::Hero => c,
        }
    }
    fn name(self) -> &'static str {
        self.pick("blockout", "standard", "hero")
    }
    fn parse(name: &str) -> Result<Self> {
        match name {
            "hero" => Ok(Self::Hero),
            "standard" => Ok(Self::Standard),
            "blockout" => Ok(Self::Blockout),
            _ => Err(error("use quality hero, standard or blockout")),
        }
    }
}

#[derive(Default)]
struct Area {
    text: String,
    /// Many small rooms get fewer boxes for each wall.
    sparse: bool,
    origins: Vec<u32>,
    line: usize,
    quality: Quality,
    made: BTreeSet<String>,
    palette: bool,
    overrides: BTreeSet<String>,
    camera: bool,
    lamps: usize,
    /// Those of rooms.
    lines: usize,
    season: String,
    /// The same for plants. Ground and landscapes may set it as well.
    climate: String,
    unit: Unit,
    inside: bool,
    named: BTreeSet<String>,
    waters: Vec<waters::Later>,
    barriers: Vec<barriers::Barrier>,
    /// The first water gets the camera of a scene without one.
    overlook: bool,
    /// A hall, cave or canyon has a floor instead of open ground.
    rooms: bool,
    /// Style of the latest hall, for furniture. Before it, that of the first.
    mood: String,
    /// Own styles, and the one the current line uses.
    styles: Styles,
    skin: Option<styles::own::Skin>,
    /// Rooms of buildings by name: the middle of the floor and the turn.
    spots: BTreeMap<String, (Vec3, f64)>,
    /// Style and number of placements of each thing by its plain name.
    stock: BTreeMap<String, (String, usize)>,
    /// Style of things that stand in no named room.
    loose: BTreeMap<String, String>,
    /// Models of things by name, style and variant.
    wares: BTreeMap<(&'static str, String, usize), String>,
    /// Chairs that turn to their table: the names of their models.
    seats: BTreeSet<String>,
    /// Models that chairs turn to.
    tables: BTreeSet<String>,
    /// Floors of rooms, halls and caves by name, and what to put on them.
    insides: BTreeMap<String, furnish::Floor>,
    /// The same for buildings, which may name their rooms alike.
    dwellings: BTreeMap<[String; 2], furnish::Floor>,
    wishes: Vec<furnish::Wish>,
    /// The `crumble` line of the building at hand.
    falling: String,
    /// Openings that get a door, and the models of doors so far.
    gates: Vec<furnish::hang::Gate>,
    hung: BTreeMap<String, String>,
    /// Kinds of things that open, burn or offer a seat.
    usable: BTreeSet<&'static str>,
    /// Rooms with `furnish=none`, by building and name.
    bare: BTreeSet<[String; 2]>,
    /// Number of materials, counted while rooms are furnished.
    paints: Option<usize>,
    /// Materials of furniture so far, with their settings.
    hues: Vec<(String, String)>,
    world_seed: u32,
    /// The area has neighbours in a larger world.
    joined: bool,
    /// Open ground, waters and spaces of the whole scene, for buildings.
    grounded: bool,
    /// Houses or a landscape, anywhere around the origin.
    wide: bool,
    lakes: Vec<waters::Later>,
    /// The script sets its own light.
    lit: bool,
    floors: Vec<[[f64; 2]; 4]>,
    houses: Vec<plots::House>,
    /// A building with a height of its own has raised or lowered the ground.
    raised: bool,
    /// Rooms of buildings below the ground.
    deep: Vec<deep::Deep>,
    /// Middle and reach of all ruins of the script.
    decay: Vec<([f64; 2], f64)>,
    /// Hills so far, and whether the script has any.
    hills: usize,
    hilly: bool,
    /// A building follows, and the camera looks at it from outside.
    overview: bool,
    /// Half the size of a landscape with an edge.
    valley: Option<[f64; 2]>,
    spaces: Vec<crate::world::Zone>,
    /// How far the building of this line stands above the ground.
    lift: f64,
    frames: Vec<[usize; 2]>,
    known: Known,
    /// Names of the finished models of all buildings by their content.
    parts: BTreeMap<String, String>,
    /// The last ground and unit of the text so far.
    seen: plots::Seen,
    /// What equal rooms of all buildings need again.
    drafts: styles::Drafts,
    /// Models of the text that were lowered already.
    lowered: super::compile::Templates,
}

pub(super) fn head(raw: &str) -> (&str, &str) {
    let line = raw.split('#').next().unwrap_or("").trim();
    line.split_once(char::is_whitespace)
        .map_or((line, ""), |(c, t)| (c, t.trim()))
}

fn shorthand(c: &str) -> bool {
    matches!(
        c,
        "quality"
            | "prefab"
            | "biome"
            | "landmark"
            | "settlement"
            | "river"
            | "decorate"
            | "interactive"
            | "lighting"
            | "hall"
            | "building"
            | "tower"
            | "dungeon"
            | "furnish"
            | "cave"
            | "canyon"
            | "landscape"
            | "style"
            | "lake"
            | "pond"
            | "sea"
            | "canal"
            | "basin"
            | "barrier"
            | "hill"
    )
}

/// The model named by a placement line, if any.
fn placed<'a>(cmd: &str, tail: &'a str) -> Option<&'a str> {
    if cmd == "field" {
        return Some(super::compile::field::model(tail));
    }
    matches!(cmd, "put" | "row" | "grid" | "ring" | "trail" | "scatter").then(|| head(tail).0)
}

/// Names declared anywhere in the script. They always win over the catalog.
fn declared(raw: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in raw.lines() {
        let (cmd, tail) = head(line);
        match cmd {
            "model" | "asset" | "prefab" | "proto" | "program" => {
                names.insert(head(tail).0.to_owned());
            }
            // A library model keeps its own name unless `as=` renames it.
            "use" => {
                let (key, args) = head(tail);
                let id = args
                    .split_ascii_whitespace()
                    .find_map(|s| s.strip_prefix("as="));
                let id = id.or(key.rsplit(':').next()).unwrap_or(key);
                names.insert(id.to_owned());
            }
            "landmark" => {
                let id = tail
                    .split_ascii_whitespace()
                    .find_map(|s| s.strip_prefix("id="));
                names.insert(id.unwrap_or("ThLandmark").to_owned());
            }
            _ => {}
        }
    }
    names
}

/// Models of the catalog, defined on their first use.
pub(super) fn listed(name: &str) -> bool {
    pieces::PREFABS.contains(&name)
        || goods::find(name).is_some()
        || ASSETS.contains(&name)
        || species(name).is_some()
}

fn option<'a>(tail: &'a str, key: &str) -> Option<&'a str> {
    tail.split_ascii_whitespace()
        .find_map(|s| s.strip_prefix(key))
}
/// The style named in a line for a space or thing.
fn style(tail: &str) -> Option<&str> {
    option(tail, "style=")
}
/// The style that furniture takes over from a line, if it sets one.
fn mood<'a>(cmd: &str, tail: &'a str, own: &Styles) -> Option<&'a str> {
    match cmd {
        "hall" | "building" | "tower" | "dungeon" => Some(style(tail).unwrap_or("stone")),
        "cave" | "canyon" => style(tail).filter(|s| own.contains_key(*s)),
        _ => None,
    }
}

impl Area {
    /// The catalog is written in metres, whatever unit the script uses.
    fn metric(&mut self, make: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        if self.unit == Unit::Metre {
            return make(self);
        }
        self.emit("unit m")?;
        make(self)?;
        self.emit("unit cm")
    }

    fn palette(&mut self) -> Result<()> {
        if !self.palette {
            self.materials()?;
            self.palette = true;
        }
        Ok(())
    }

    /// `put lamp 2,1` defines the catalog model on its first use. Where both
    /// catalogs share a name the detailed prefab is chosen.
    fn supply(&mut self, name: &str) -> Result<()> {
        if self.inside || !listed(name) || !self.named.insert(name.to_owned()) {
            return Ok(());
        }
        self.metric(|s| {
            if pieces::PREFABS.contains(&name) {
                s.palette()?;
                s.piece(name, name, "")
            } else if let Some(kind) = species(name) {
                s.plant(name, kind)
            } else {
                s.emit(&format!("asset {name} {name}"))
            }
        })
    }
    /// A plant in its variants, as the season and the quality want it.
    fn plant(&mut self, name: &str, kind: &Species) -> Result<()> {
        let mut text = format!("asset {name} {} variants={}", kind.name, kind.variants);
        if !self.climate.is_empty() && self.climate != "summer" {
            text += &format!(" season={}", self.climate);
        }
        if self.quality != Quality::Hero {
            text += self.quality.pick(" detail=0.4", " detail=0.7", "");
        }
        if kind.crown > 0. {
            text += " colliders=1";
        }
        self.emit(&text)
    }
    /// Furniture takes the style of its room, and its copies differ a little.
    /// Returns the models to draw where the plain name does not fit.
    fn stock(&mut self, thing: &'static goods::Thing, cmd: &str, tail: &str) -> Result<String> {
        let name = thing.name;
        if self.inside || self.named.contains(name) && !self.stock.contains_key(name) {
            return Ok(String::new());
        }
        let room = option(tail, "in=").and_then(|s| self.insides.get(s));
        let style = match room {
            Some(room) => room.style.clone(),
            None => {
                let mood = if self.mood.is_empty() {
                    "stone"
                } else {
                    &self.mood
                };
                let first = self.loose.entry(name.to_owned());
                first.or_insert_with(|| mood.to_owned()).clone()
            }
        };
        let style = self.furniture(&style);
        if self.named.insert(name.to_owned()) {
            self.define(name, thing, &style, 0)?;
            self.stock.insert(name.to_owned(), (style.clone(), 0));
            self.wares.insert((name, style.clone(), 0), name.to_owned());
            self.meet(name, name);
        }
        let count = |s: Option<&str>| s.and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
        let next = tail.split_ascii_whitespace().nth(1);
        let copies = match cmd {
            "put" => 1,
            "row" | "ring" => count(next),
            "grid" => {
                let (a, b) = next.and_then(|s| s.split_once(',')).unwrap_or_default();
                count(Some(a)).saturating_mul(count(Some(b)))
            }
            // Some copies may find no place, and each model needs one.
            _ => 0,
        };
        let all = goods::variants(name);
        let used = &mut self.stock.get_mut(name).unwrap().1;
        let from = *used;
        *used += copies;
        let looks: Vec<_> = (0..copies.min(all))
            .map(|i| self.ware(thing, &style, (from + i) % all))
            .collect::<Result<_>>()?;
        let looks = if looks.is_empty() {
            vec![self.ware(thing, &style, 0)?]
        } else {
            looks
        };
        Ok(if looks == [name] {
            String::new()
        } else {
            format!(" look={}", looks.join("/"))
        })
    }
    /// Remember what a model is for chairs beside a table.
    fn meet(&mut self, name: &str, kind: &str) {
        match kind {
            "chair" | "throne" | "bench" => self.seats.insert(name.to_owned()),
            "table" | "desk" | "counter" | "stand" => self.tables.insert(name.to_owned()),
            _ => false,
        };
    }
    /// The model of a thing in a style, defined on its first use.
    fn ware(
        &mut self,
        thing: &'static goods::Thing,
        style: &str,
        variant: usize,
    ) -> Result<String> {
        let style = self.furniture(style);
        let key = (thing.name, style.to_owned(), variant);
        if let Some(name) = self.wares.get(&key) {
            return Ok(name.clone());
        }
        let mut name = format!("Th_{}_{}", thing.name, style.replace(':', "_"));
        if variant > 0 {
            name += &format!("_{}", variant + 1);
        }
        self.define(&name, thing, &style, variant)?;
        self.wares.insert(key, name.clone());
        Ok(name)
    }
    /// The style of the furniture in a room of this style.
    fn furniture(&self, style: &str) -> String {
        let own = self.styles.get(style).and_then(|o| o.furniture());
        own.unwrap_or(style).to_owned()
    }
    fn define(
        &mut self,
        name: &str,
        thing: &'static goods::Thing,
        style: &str,
        variant: usize,
    ) -> Result<()> {
        let style = &*self.furniture(style);
        let own = self.chosen(style)?;
        self.wear(style, own, "put")?;
        let done = self.metric(|s| s.good(name, thing, Some(style), "", variant));
        self.skin = None;
        done
    }
    /// A chair beside a table turns to it unless the line has its own yaw.
    fn facing(&self, tail: &str) -> Option<&'static str> {
        if !self.seats.contains(head(tail).0) || option(tail, "yaw=").is_some() {
            return None;
        }
        let turns = [
            ("front=", "180"),
            ("right=", "-90"),
            ("left=", "90"),
            ("behind=", "0"),
        ];
        turns.into_iter().find_map(|(side, yaw)| {
            let target = option(tail, side)?.split(':').next()?;
            self.tables.contains(target).then_some(yaw)
        })
    }

    fn emit(&mut self, text: &str) -> Result<()> {
        let own = self.renamed(text);
        let text = own.as_deref().unwrap_or(text);
        if self.text.len() + text.len() + 1 > crate::MAX_EXPANDED {
            return Err(Diagnostic::limit(
                "expanded_script_bytes",
                crate::MAX_EXPANDED,
            ));
        }
        let text = text.trim_end();
        if !text.is_empty() {
            self.origins
                .extend(std::iter::repeat_n(self.line as u32, text.lines().count()));
            self.text.push_str(text);
            self.text.push('\n');
        }
        Ok(())
    }

    fn line(&mut self, raw: &str) -> Result<()> {
        let (cmd, tail) = head(raw);
        if cmd.is_empty() {
            return Ok(());
        }
        if raw.len() > 131072 {
            return Err(Diagnostic::limit("line_bytes", 131072));
        }
        if self.text.is_empty() && cmd != "world" {
            return Err(error("the first instruction must be world NAME"));
        }
        if cmd == "unit" && !self.inside {
            self.unit = Unit::parse(tail)?;
        }
        let mut look = String::new();
        if let Some(name) = placed(cmd, tail) {
            match goods::find(name) {
                Some(thing) => look = self.stock(thing, cmd, tail)?,
                None => self.supply(name)?,
            }
            if let Some(yaw) = self.facing(tail) {
                look += &format!(" yaw={yaw}");
            }
        }
        if cmd == "field" && !self.climate.is_empty() && option(tail, "season=").is_none() {
            look += &format!(" season={}", self.climate);
        }
        if cmd == "field" && self.quality != Quality::Hero && option(tail, "detail=").is_none() {
            look += self.quality.pick(" detail=0.4", " detail=0.7", "");
        }
        let inside;
        let (raw, tail) = if !look.is_empty() && !self.inside {
            inside = format!("{}{look}", raw.split('#').next().unwrap_or("").trim_end());
            (inside.as_str(), head(&inside).1)
        } else {
            (raw, tail)
        };
        let inside;
        let (raw, tail) = if cmd == "put" && tail.contains(" in=") {
            inside = self.indoors(tail)?;
            (inside.as_str(), head(&inside).1)
        } else {
            (raw, tail)
        };
        let way;
        let (raw, tail) = if cmd == "path" && (tail.contains(" to=") || tail.contains("from=")) {
            way = self.approach(tail)?;
            (way.as_str(), head(&way).1)
        } else {
            (raw, tail)
        };
        let plain;
        let (raw, tail) = if cmd == "path"
            && self.quality != Quality::Hero
            && super::compile::ground::modelled(tail.split('#').next().unwrap_or(""))
        {
            let line = raw.split('#').next().unwrap_or("").trim_end();
            plain = format!("{line} detail={}", self.quality.name());
            (plain.as_str(), head(&plain).1)
        } else {
            (raw, tail)
        };
        if cmd == "barrier" && !self.inside {
            self.fence(tail);
            return Ok(());
        }
        // The shape of the same name inside a model.
        if !shorthand(cmd) || cmd == "barrier" {
            if matches!(cmd, "mat" | "material") {
                self.overrides.insert(head(tail).0.into());
            }
            return self.emit(raw);
        }
        if let Some(name) = mood(cmd, tail, &self.styles) {
            self.mood = name.into();
        }
        if cmd == "hill" {
            let mut w = Words::parse(tail, self.unit)?;
            self.hill(&mut w)?;
            return w.finish();
        }
        if waters::natural(cmd, tail) {
            self.later(cmd, tail);
            return Ok(());
        }
        let name = match cmd {
            "hall" | "cave" | "canyon" => style(tail).unwrap_or(""),
            "prefab" if goods::find(head(head(tail).1).0).is_some() => {
                style(tail).unwrap_or(&self.mood)
            }
            _ => "",
        }
        .to_owned();
        let own = self.chosen(&name)?;
        let several = matches!(
            cmd,
            "prefab" | "landmark" | "hall" | "cave" | "canyon" | "furnish"
        );
        if !several && !self.made.insert(cmd.into()) {
            return Err(error(format!("duplicate {cmd} block")));
        }
        let mut w = Words::parse(tail, self.unit)?;
        if let Some(own) = &own {
            own.fill(cmd, &mut w);
        }
        if cmd == "quality" {
            if self.palette || self.made.len() > 1 {
                return Err(error("put quality before the first area command"));
            }
            self.quality = Quality::parse(w.next("a quality level")?)?;
            return w.finish();
        }
        if cmd == "furnish" {
            self.furnish(&mut w)?;
            return w.finish();
        }
        if cmd == "interactive" {
            self.interactive(&mut w)?;
            return w.finish();
        }
        if cmd == "lighting" {
            self.metric(|s| s.lighting(&mut w))?;
            return w.finish();
        }
        let done = self.metric(|s| {
            s.palette()?;
            s.wear(&name, own.clone(), cmd)?;
            s.block(cmd, &mut w)
        });
        self.skin = None;
        done?;
        w.finish()
    }

    /// `put table 2,1 in=Kitchen` counts from the middle of a room.
    fn indoors(&self, tail: &str) -> Result<String> {
        let mut words: Vec<_> = tail.split_ascii_whitespace().collect();
        let mut take = |key: &str| {
            let i = words.iter().position(|w| w.starts_with(key))?;
            Some(words.remove(i)[key.len()..].to_owned())
        };
        let room = take("in=").unwrap_or_default();
        let yaw = take("yaw=").map_or(Ok(0.), |s| num(&s))?;
        let Some((mid, turn)) = self.spots.get(&room) else {
            return Err(error(format!(
                "unknown room {room:.48}, in= names a room of a building above this line"
            ))
            .detail("option", "in"));
        };
        if words.len() < 2 || words[1].contains('=') {
            return Err(
                error("in= needs a position, for example put table 2,1 in=Kitchen")
                    .detail("option", "in"),
            );
        }
        let p = self.unit.place(words[1])?;
        let (s, c) = libm::sincos(turn.to_radians());
        let k = 1. / self.unit.metres();
        let at = [
            mid.x + p.x * c - p.y * s,
            mid.y + p.x * s + p.y * c,
            mid.z + p.z,
        ]
        .map(|v| spaces::neat(v) * k);
        let at = at.map(|v| spaces::neat(v).to_string()).join(",");
        let yaw = format!("yaw={}", spaces::neat(yaw + turn));
        words[1] = &at;
        words.push(&yaw);
        Ok(format!("put {}", words.join(" ")))
    }

    fn block(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        self.palette()?;
        match cmd {
            "prefab" => {
                let name = w.name()?;
                let kind = w.name()?;
                let mut options = String::new();
                for k in [
                    "at",
                    "scale",
                    "yaw",
                    "snap",
                    "spacing",
                    "variants",
                    "seed",
                    "atlas",
                    "bake",
                    "lod",
                    "colliders",
                    "odd",
                ] {
                    let Some(v) = w.pop(k) else { continue };
                    // Lengths go into a metric block.
                    let v = w.unit.metric(k, v)?;
                    options.push_str(&format!(" {k}={v}"));
                }
                if w.flag("lit")? {
                    if kind != "lamp" {
                        let why = "lit=true is for lamp, give other models a glow line";
                        return Err(error(why).detail("option", "lit"));
                    }
                    options.push_str(pieces::LIT);
                }
                let style = w.pop("style");
                match goods::find(kind) {
                    Some(thing) => {
                        self.meet(name, kind);
                        self.made.insert("prefab good".into());
                        self.good(name, thing, style, &options, 0)?
                    }
                    None if style.is_some() => {
                        let why = "style= is for furniture such as table, chair or chest";
                        return Err(error(why).detail("option", "style"));
                    }
                    None => self.piece(name, kind, &options)?,
                }
            }
            "biome" => self.biome(w)?,
            "landmark" => self.landmark(w)?,
            "settlement" => self.settlement(w)?,
            "river" => self.river(w)?,
            "decorate" => self.decorate(w)?,
            "hall" | "cave" => {
                let kind = w.pop("furnish");
                let usual = if cmd == "hall" { "ThHall" } else { "ThCave" };
                let id = w.clone().pop("id").unwrap_or(usual);
                if cmd == "hall" {
                    self.hall(w)?;
                } else {
                    self.cave(w)?;
                }
                if let Some(kind) = kind {
                    self.wish(self.line, id, kind)?;
                }
            }
            "canyon" => self.canyon(w)?,
            "landscape" => self.landscape(w)?,
            _ => unreachable!(),
        }
        Ok(())
    }
}

pub(super) fn expand<'a>(text: &'a str, packs: &Styles) -> Result<Source<'a>> {
    expand_with(text, packs, &|s| Ok(s), None)
}
/// `link` adds the models of libraries, which furniture has to walk around.
pub(super) fn expand_with<'a>(
    text: &'a str,
    packs: &Styles,
    link: furnish::Link<'_>,
    memory: Option<&furnish::Memory>,
) -> Result<Source<'a>> {
    let raw = text.trim_start_matches('\u{feff}');
    if let Some(stage) = village::stage(raw, packs)? {
        let done = expand_with(&stage.text, packs, link, memory).map_err(|e| stage.blame(e))?;
        return Ok(stage.finish(done));
    }
    let named = declared(raw);
    if !raw.lines().map(head).any(|(cmd, tail)| {
        shorthand(cmd)
            || placed(cmd, tail).is_some_and(|s| listed(s) && !named.contains(s))
            || cmd == "use" && packs.contains_key(head(tail).0)
    }) {
        return Ok(Source {
            text: Cow::Borrowed(text),
            origins: vec![],
            linked: false,
            quality: "custom",
            styles: Styles::new(),
            spaces: vec![],
            frames: vec![],
            known: Known::default(),
            stage: None,
            made: Default::default(),
        });
    }
    let mut scene = Area {
        named,
        ..Area::default()
    };
    // Styles count for the whole script, wherever they stand.
    let mut skip = vec![false; raw.lines().count()];
    let mut own = Styles::new();
    for block in scan(raw)? {
        let (name, style) = block.read()?;
        let at = block.first + 1;
        if own.insert(name.clone(), Arc::new(style)).is_some() {
            return Err(error(format!("duplicate style {name}")).detail("line", at));
        }
        skip[block.first..=block.last].fill(true);
        skip[block.first] = false;
    }
    let mut linked = false;
    for (i, line) in raw.lines().enumerate() {
        let (cmd, tail) = head(line);
        let (key, args) = head(tail);
        if let Some(style) = packs.get(key).filter(|_| cmd == "use") {
            let (name, new) = styles::own::import(key, args, style)
                .map_err(|e| e.detail("line", i + 1).detail("entry", key))?;
            if own.insert(name.clone(), Arc::new(new)).is_some() {
                let why = format!("duplicate style {name}, rename one with as=NAME");
                return Err(error(why).detail("line", i + 1));
            }
            linked = true;
        }
    }
    scene.styles = packs.clone();
    scene.styles.extend(own.clone());
    scene.survey(raw);
    scene.decay = styles::gate::ruins(raw);
    for line in raw.lines() {
        let (c, t) = head(line);
        match c {
            "camera" => scene.camera = true,
            "world" if scene.world_seed == 0 => {
                scene.world_seed = option(t, "seed=").and_then(|s| s.parse().ok()).unwrap_or(1);
                scene.joined = option(t, "origin=").is_some();
            }
            "hall" | "cave" | "canyon" | "building" | "tower" | "dungeon" => {
                scene.rooms = true;
                scene.overview |= matches!(c, "building" | "tower" | "dungeon") && scene.grounded;
                if scene.mood.is_empty() {
                    scene.mood = mood(c, t, &scene.styles).unwrap_or("").into();
                }
            }
            "ground" | "landscape" if scene.climate.is_empty() => {
                scene.climate = option(t, "season=").unwrap_or("").into();
            }
            "biome" => {
                scene.season = t
                    .split_ascii_whitespace()
                    .filter(|s| !s.contains('='))
                    .nth(1)
                    .unwrap_or("autumn")
                    .into();
                scene.climate = option(t, "season=").unwrap_or(&scene.season).into();
            }
            _ => {}
        }
    }
    // Open repeat blocks. Their end follows the end of the models inside.
    let mut depth = 0usize;
    // The open building, and those that are not drawn yet.
    let mut house: Option<rehearse::House<'_>> = None;
    let mut ahead = Some(rehearse::houses(raw, &skip));
    for (i, s) in raw.lines().enumerate() {
        let (cmd, tail) = head(s);
        if skip[i] {
            continue;
        }
        if let Some((start, name, mut lines)) = house.take() {
            if cmd != "end" {
                if !cmd.is_empty() {
                    lines.push((i + 1, s));
                }
                house = Some((start, name, lines));
                continue;
            }
            let all = lines.iter().map(|l| l.1).chain([name]);
            linked |= all
                .filter_map(style)
                .any(|s| packs.contains_key(s) && !own.contains_key(s));
            scene.line = start;
            scene.mood = style(name).unwrap_or("stone").into();
            scene
                .metric(|a| {
                    a.palette()?;
                    a.building(name, &lines)
                })
                .map_err(|e| {
                    if e.field("line").is_null() {
                        e.detail("line", start)
                    } else {
                        e
                    }
                })?;
            continue;
        }
        if scene.inside && shorthand(cmd) && cmd != "barrier" {
            return Err(error("area commands belong outside model blocks").detail("line", i + 1));
        }
        if depth > 0 && shorthand(cmd) && cmd != "prefab" {
            let why = format!("repeat copies placements only, move {cmd} outside");
            return Err(error(why).detail("line", i + 1));
        }
        if cmd == "building" {
            if scene.text.is_empty() {
                let e = error("the first instruction must be world NAME");
                return Err(e.detail("line", i + 1));
            }
            if let Some(all) = ahead.take() {
                scene.rehearse(&all);
            }
            house = Some((i + 1, tail, vec![]));
            continue;
        }
        if matches!(cmd, "tower" | "dungeon") {
            if scene.text.is_empty() {
                let e = error("the first instruction must be world NAME");
                return Err(e.detail("line", i + 1));
            }
            let outside = |s: &str| packs.contains_key(s) && !own.contains_key(s);
            linked |= [style(tail), option(tail, "deep=")]
                .into_iter()
                .flatten()
                .any(outside);
            scene.line = i + 1;
            scene.mood = style(tail).unwrap_or("stone").into();
            scene
                .metric(|a| {
                    a.palette()?;
                    if cmd == "tower" {
                        a.tower(tail)
                    } else {
                        a.dungeon(tail)
                    }
                })
                .map_err(|e| e.detail("line", i + 1))?;
            continue;
        }
        match cmd {
            "model" => scene.inside = true,
            "repeat" if !scene.inside => depth += 1,
            "end" if !scene.inside => depth = depth.saturating_sub(1),
            "end" => scene.inside = false,
            _ => {}
        }
        if !scene.inside
            && !scene.text.is_empty()
            && (cmd == "style" || cmd == "use" && packs.contains_key(head(tail).0))
        {
            continue;
        }
        linked |= style(tail)
            .is_some_and(|s| shorthand(cmd) && packs.contains_key(s) && !own.contains_key(s));
        scene.line = i + 1;
        scene.line(s).map_err(|e| e.detail("line", i + 1))?;
    }
    if let Some((start, ..)) = house {
        return Err(error("missing end for building").detail("line", start));
    }
    scene.waters()?;
    scene.barriers()?;
    scene.fulfil(link, memory)?;

    let mut source = Source {
        text: Cow::Owned(scene.text),
        origins: scene.origins,
        linked,
        quality: scene.quality.name(),
        styles: own,
        spaces: scene.spaces,
        frames: scene.frames,
        known: scene.known,
        stage: None,
        made: scene.lowered,
    };
    lands::drain(&mut source)?;
    Ok(source)
}
