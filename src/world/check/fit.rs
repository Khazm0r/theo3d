//! Things that do not belong where they stand: a gravestone in a bedroom, a
//! bed under the open sky, a fire against a tent, a shelf that faces a wall.
//!
//! The name of a model tells what it is, the name or the furniture of a room
//! what happens there. A room or thing without a known meaning is never
//! reported, and neither is what the catalog places itself.
mod words;
use super::*;
pub(crate) use words::{PLACES, SITES, VILLAGE};
use words::{Rule, title};

/// Smaller things are toys and ornaments.
const SMALL: f64 = 0.5;
/// How high above the floor something still stands on it.
const FOOT: f64 = 0.5;
/// Beside a room, where a niche or a porch may be.
const BESIDE: f64 = 1.;
/// Free depth that people need before a piece of furniture.
const BEFORE: f64 = 0.45;
/// Free ground around a fire.
const SPARKS: f64 = 0.5;
/// Between a well and a grave.
const CLEAN: f64 = 0.8;

/// An open place with a name, `site NAME KIND x,y W,D`.
#[derive(Clone)]
pub(crate) struct Site {
    pub kind: &'static str,
    /// Its name, line and extent. The height is 0.
    pub zone: Zone,
}
/// `fits NAME PLACES`.
#[derive(Clone)]
pub(crate) struct Fits {
    pub name: String,
    pub places: Vec<&'static str>,
    pub line: usize,
}
/// What the script tells about rooms and things.
#[derive(Clone, Default)]
pub(crate) struct Known {
    /// Furnished rooms and pieces of ground, caves and canyons.
    pub rooms: Vec<(Zone, &'static str)>,
    /// Models of the catalog and what they are.
    pub things: BTreeMap<String, &'static str>,
    pub sites: Vec<Site>,
    /// The ground of villages. Only marks ask for it.
    pub villages: Vec<Site>,
    pub fits: Vec<Fits>,
    /// Lines with `odd=true`.
    pub odd: HashSet<usize>,
    /// Rooms whose vault fell in on purpose: the middle of their floors.
    pub fallen: Vec<Vec3>,
    /// Hills too steep to walk: their line, the edge of the top and the slope.
    pub steep: Vec<(usize, Vec3, f64)>,
}

/// What is known about one model.
#[derive(Clone, Copy, Default)]
struct Sort<'a> {
    rule: Option<&'static Rule>,
    fits: Option<&'a Fits>,
    /// A catalog thing with its front at -Y.
    front: bool,
}
impl Sort<'_> {
    fn is(&self, name: &str) -> bool {
        self.rule.is_some_and(|r| r.name == name)
    }
}

/// Where something stands.
enum Spot {
    /// Index of the room.
    Room(usize),
    Site(usize),
    Open,
}

pub(super) fn inspect(scene: &Scene<'_>, rooms: &[Zone]) -> Vec<Finding> {
    let facts = scene.input.facts;
    let known = &facts.known;
    let sorts = scene.sorts();
    let any = |s: &Sort<'_>| s.rule.is_some() || s.fits.is_some() || s.front;
    // Pieces of a large model count once.
    let mut seen = HashSet::new();
    let list: Vec<_> = (scene.items.iter())
        .filter(|i| any(&sorts[i.place.model]) && !i.ground && seen.insert(i.group))
        .collect();
    if list.is_empty() {
        return vec![];
    }
    // The catalog knows what it does, and `odd=true` is meant so.
    let mut quiet = known.odd.clone();
    quiet.extend(facts.frames.iter().flat_map(|[a, b]| *a..=*b));
    quiet.extend(known.rooms.iter().map(|(z, _)| z.line));
    let own = |i: &Item<'_>| !quiet.contains(&i.line);
    let map = Map::new(scene, rooms);
    let burns = |i: &&&Item<'_>| sorts[i.place.model].rule.is_some_and(|r| r.burns);
    let burning: Vec<_> = list.iter().filter(burns).copied().collect();
    let mut found = vec![];
    for item in &list {
        let sort = &sorts[item.place.model];
        if own(item) {
            found.extend(map.place(item, sort));
            if sort.front {
                found.extend(scene.turned(item));
            }
        }
        if sort.is(words::FIRE) {
            found.extend(scene.sparks(item, &burning, own));
        }
    }
    let all = |name: &'static str| {
        let sorts = &sorts;
        list.iter().filter(move |i| sorts[i.place.model].is(name))
    };
    for well in all(words::WELL) {
        // One reason to move it is enough.
        if found.iter().any(|f| f.at == foot(well.bounds)) {
            continue;
        }
        let grave = all(words::GRAVE).find(|g| {
            let (a, b) = (g.bounds, well.bounds);
            let gap = (a.min - b.max).max(b.min - a.max);
            gap.max_element() < CLEAN && (own(well) || own(g))
        });
        found.extend(grave.map(|g| {
            let text = |m: &str, o: &str| format!("{m} stands beside {o}, keep a well off graves");
            scene.beside(well, g, own(well), text)
        }));
    }
    found
}

/// What happens in each room, and the open places with a name.
pub(super) fn meaning(scene: &Scene<'_>, rooms: &[Zone]) -> (Vec<Vec<&'static str>>, Vec<Site>) {
    let map = Map::new(scene, rooms);
    let mut kinds = map.kinds;
    kinds.resize(rooms.len(), vec![]);
    (kinds, map.sites)
}

/// Middle of the lower side.
fn foot(b: Bounds) -> Vec3 {
    ((b.min + b.max) * 0.5).with_z(b.min.z)
}

impl<'a> Scene<'a> {
    /// What each model is, by its name.
    fn sorts(&self) -> Vec<Sort<'a>> {
        let known = &self.input.facts.known;
        let sort = |id: &str| {
            // Pieces and variants, `Grave__2` and `Grave__v2`.
            let mut name = id;
            while let Some((a, b)) = name.rsplit_once("__") {
                let n = b.strip_prefix('v').unwrap_or(b);
                if a.is_empty() || n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    break;
                }
                name = a;
            }
            let kind = known.things.get(name).copied();
            let own = |n: &str| known.fits.iter().find(|f| f.name == n);
            // Parts of generated scenery, `ThCanopy`.
            let made = |c: u8| c == b'_' || c.is_ascii_uppercase();
            let made = name.starts_with("Th") && name.as_bytes().get(2).is_some_and(|c| made(*c));
            Sort {
                rule: match kind {
                    None if made => None,
                    _ => words::rule(kind.unwrap_or(name)),
                },
                fits: own(name).or_else(|| own(kind?)),
                front: kind.is_some_and(|k| words::FRONTS.contains(&k)),
            }
        };
        let all = self.input.job.prototypes.iter();
        all.map(|p| sort(&p.id)).collect()
    }

    /// The word of the script for a thing. The catalog adds style and number.
    fn label(&self, item: &Item<'_>) -> String {
        let name = self.name(item);
        let kind = self.input.facts.known.things.get(&name);
        let kind = kind.filter(|_| name.starts_with("Th_"));
        kind.map_or(name, |k| (*k).to_owned())
    }

    /// How many of five points of a thing have something above them.
    fn covered(&self, item: &Item<'_>) -> usize {
        let b = item.bounds;
        let mid = (b.min + b.max) * 0.5;
        let half = (b.max - b.min) * 0.3;
        let at = [[0., 0.], [1., 1.], [-1., 1.], [1., -1.], [-1., -1.]];
        at.iter()
            .map(|[x, y]| mid + Vec3::new(x * half.x, y * half.y, 0.))
            .filter(|p| self.other(*p, Vec3::Z, item.group, f64::INFINITY).is_some())
            .count()
    }

    /// A finding about two things, at the line that the author can change.
    fn beside(
        &self,
        a: &Item<'_>,
        b: &Item<'_>,
        first: bool,
        text: impl Fn(&str, &str) -> String,
    ) -> Finding {
        let (item, other) = if first { (a, b) } else { (b, a) };
        Finding {
            near: (other.line > 0 && other.line != item.line).then_some(other.line),
            model: self.name(item),
            ..Finding::new(
                "odd",
                foot(item.bounds),
                item.line,
                text(&self.label(a), &self.label(b)),
            )
        }
    }

    /// An open fire close to one of these things.
    fn sparks(
        &self,
        fire: &Item<'_>,
        burning: &[&Item<'_>],
        own: impl Fn(&Item<'_>) -> bool,
    ) -> Option<Finding> {
        let b = fire.bounds;
        let size = b.max - b.min;
        // Seats around a fire may belong to its model.
        let wide = (0.5 * size.x.max(size.y)).min(0.8);
        let p = foot(b);
        let near = |o: &&&Item<'_>| {
            let more = Vec3::splat(wide + SPARKS);
            let b = o.bounds;
            p.cmpge(b.min - more).all() && p.cmple(b.max + more).all() && (own(fire) || own(o))
        };
        let near: Vec<_> = burning.iter().filter(near).collect();
        if near.is_empty() {
            return None;
        }
        // The open front of a tent stops no ray.
        let before = near.iter().find(|o| {
            let gap = self.gap(o, p);
            let high = Vec3::Z * 0.5;
            let way = foot(o.bounds) - p;
            let way = way.with_z(0.).normalize_or_zero();
            // A wall between the two is enough.
            let free = || {
                let hit = self.other(p + high, way, fire.group, gap);
                hit.is_none_or(|h| self.items[h.2].group == o.group)
            };
            gap > 0. && gap < wide + 0.25 && free()
        });
        let ray = |i: i32| {
            let (s, c) = libm::sincos((f64::from(i / 3) * 15.).to_radians());
            let high = [0.3, 0.7, 1.1][(i % 3) as usize];
            let dir = Vec3::new(c, s, 0.);
            let (_, _, k) = self.other(p + Vec3::Z * high, dir, fire.group, wide + SPARKS)?;
            near.iter().find(|o| o.group == self.items[k].group)
        };
        let hit = before.or_else(|| (0..72).find_map(ray))?;
        let text = |fire: &str, other: &str| {
            format!("{other} can catch fire, keep it a metre away from {fire}")
        };
        Some(self.beside(fire, hit, own(fire), text))
    }
    /// How far a point lies outside of the turned rectangle around a thing.
    fn gap(&self, item: &Item<'_>, p: Vec3) -> f64 {
        let b = self.input.models[item.place.model].bounds;
        let (s, c) = libm::sincos(f64::from(item.place.yaw).to_radians());
        let d = (p - point(item.place.at)) / f64::from(item.place.scale);
        let [x, y] = [c * d.x + s * d.y, c * d.y - s * d.x];
        let x = (b.min.x - x).max(x - b.max.x).max(0.);
        let y = (b.min.y - y).max(y - b.max.y).max(0.);
        x.hypot(y) * f64::from(item.place.scale)
    }

    /// A shelf or stove whose front looks at a wall close by.
    fn turned(&self, item: &Item<'_>) -> Option<Finding> {
        let b = self.input.models[item.place.model].bounds;
        let (mid, size) = ((b.min + b.max) * 0.5, b.max - b.min);
        let reach = f64::from(item.place.scale) * 0.5 * size.y + BEFORE;
        // A wall is part of a building, or as high and wide as one.
        let wall = |k: usize| {
            let o = &self.items[k];
            let s = o.bounds.max - o.bounds.min;
            let large = s.z > 2.2 && s.x.max(s.y) > 1.5 && o.built && !self.finished(o);
            !o.ground && (o.frame || large)
        };
        let blocked = |side: f64| {
            [-0.35, 0., 0.35].into_iter().all(|x| {
                [-0.15, 0.3].into_iter().all(|z| {
                    let p = mid + Vec3::new(x * size.x, 0., z * size.z);
                    let [p, q] = [p, p + Vec3::Y * side].map(|p| item.place.transform(p));
                    let hit = self.other(p, (q - p).normalize(), item.group, reach);
                    hit.is_some_and(|h| wall(h.2))
                })
            })
        };
        // In a niche between two walls it is just narrow.
        if !blocked(-1.) || blocked(1.) {
            return None;
        }
        let model = self.name(item);
        let thing = self.label(item);
        let fix = format!("the front of {thing} looks at the wall, add 180 to its yaw");
        Some(Finding {
            model,
            ..Finding::new("odd", foot(item.bounds), item.line, fix)
        })
    }
}

/// Rooms and sites with their meaning.
struct Map<'a> {
    scene: &'a Scene<'a>,
    rooms: &'a [Zone],
    /// All that is known about each room. Empty if that is nothing.
    kinds: Vec<Vec<&'static str>>,
    sites: Vec<Site>,
    squares: HashMap<[i32; 2], Vec<usize>>,
}
impl<'a> Map<'a> {
    fn new(scene: &'a Scene<'a>, rooms: &'a [Zone]) -> Self {
        let input = scene.input;
        let known = &input.facts.known;
        // The planned size of a picture says nothing about what is inside.
        let planned = input.zones.is_empty() && input.facts.spaces.is_empty();
        let rooms = if planned { &[] } else { rooms };
        let mut told = HashMap::<_, Vec<&'static str>>::new();
        let names: HashSet<_> = rooms.iter().map(|r| (&r.group, &r.name)).collect();
        let mut sites = known.sites.clone();
        for (zone, kind) in &known.rooms {
            told.entry((&zone.group, &zone.name))
                .or_default()
                .push(kind);
            // `furnish 4,2 camp size=6,6` on open ground.
            if !names.contains(&(&zone.group, &zone.name)) {
                sites.push(Site {
                    kind,
                    zone: zone.clone(),
                });
            }
        }
        let kinds = rooms.iter().map(|r| {
            let mut all = told.get(&(&r.group, &r.name)).cloned().unwrap_or_default();
            all.retain(|k| *k != "empty" && *k != "passage");
            all.extend(words::room(&r.name));
            all
        });
        let kinds = kinds.collect();
        let mut squares = HashMap::<_, Vec<_>>::new();
        for (i, r) in rooms.iter().enumerate() {
            let [a, b, c, d] = r.area(BESIDE);
            let area = Bounds {
                min: Vec3::new(a, b, 0.),
                max: Vec3::new(c, d, 0.),
            };
            for at in square(area) {
                squares.entry(at).or_default().push(i);
            }
        }
        Self {
            scene,
            rooms,
            kinds,
            sites,
            squares,
        }
    }

    /// The room or place of a thing, nothing for one on a table or in a wall.
    fn spot(&self, b: Bounds) -> Option<Spot> {
        let p = foot(b);
        let at = square(Bounds { min: p, max: p }).next()?;
        let near = self.squares.get(&at).map_or(&[][..], Vec::as_slice);
        let within = |z: &Zone, more: f64| {
            let [x, y] = z.local(p);
            x.abs() < 0.5 * z.size.x + more && y.abs() < 0.5 * z.size.y + more
        };
        let up = |i: usize| p.z - self.rooms[i].at.z;
        let rooms = near.iter().copied();
        let floor = rooms
            .clone()
            .filter(|i| within(&self.rooms[*i], 0.) && (-1. ..FOOT).contains(&up(*i)))
            .min_by(|a, b| up(*a).abs().total_cmp(&up(*b).abs()));
        if let Some(i) = floor {
            return Some(Spot::Room(i));
        }
        let beside = |i: usize| {
            let r = &self.rooms[i];
            within(r, BESIDE) && (-1. ..r.size.z + 1.).contains(&up(i))
        };
        if rooms.clone().any(beside) {
            return None;
        }
        let area = |i: &usize| self.sites[*i].zone.size.x * self.sites[*i].zone.size.y;
        let site = (0..self.sites.len())
            .filter(|i| within(&self.sites[*i].zone, 0.))
            .min_by(|a, b| area(a).total_cmp(&area(b)));
        Some(site.map_or(Spot::Open, Spot::Site))
    }

    fn place(&self, item: &Item<'_>, sort: &Sort<'_>) -> Option<Finding> {
        let size = item.bounds.max - item.bounds.min;
        if sort.rule.is_none() && sort.fits.is_none() {
            return None;
        }
        let spot = self.spot(item.bounds)?;
        let (what, better) = if let Some(f) = sort.fits {
            if self.allowed(&f.places, &spot, item) {
                return None;
            }
            ("it".to_owned(), &f.places[..])
        } else {
            let rule = sort.rule?;
            if size.max_element() < SMALL || size.z < rule.high || !self.odd(rule, &spot, item) {
                return None;
            }
            (rule.name.to_owned(), rule.better)
        };
        let model = self.scene.name(item);
        let (place, room) = match spot {
            Spot::Room(i) => {
                let name = self.rooms[i].name.clone();
                let kind = self.kinds[i].first();
                let kind = kind.map_or("this room".into(), |k| format!("a {}", title(k)));
                (format!("in {kind}"), name)
            }
            Spot::Site(i) => {
                let s = &self.sites[i];
                (format!("in a {}", title(s.kind)), s.zone.name.clone())
            }
            Spot::Open => ("under the open sky".into(), String::new()),
        };
        let to = self.better(better, foot(item.bounds));
        let thing = self.scene.label(item);
        let fix = format!("{thing} stands {place}, {what} belongs {to}. If meant so: odd=true");
        Some(Finding {
            model,
            room,
            ..Finding::new("odd", foot(item.bounds), item.line, fix)
        })
    }

    /// Whether the usual rule calls this place odd.
    fn odd(&self, rule: &Rule, spot: &Spot, item: &Item<'_>) -> bool {
        let sky = || !self.rooms.is_empty() && self.scene.covered(item) == 0;
        match spot {
            Spot::Room(i) => {
                let kinds = &self.kinds[*i];
                let open = kinds.iter().all(|k| SITES.contains(k));
                let wrong = kinds.iter().all(|k| rule.odd_in(k));
                // A ruin without a roof is no bedroom any more.
                !kinds.is_empty()
                    && (wrong && self.scene.covered(item) > 2
                        || open
                            && (rule.open).is_some_and(|ok| kinds.iter().all(|k| !ok.contains(k)))
                            && sky())
            }
            Spot::Site(i) => {
                let kind = self.sites[*i].kind;
                rule.odd_in(kind)
                    || SITES.contains(&kind)
                        && rule.open.is_some_and(|ok| !ok.contains(&kind))
                        && sky()
            }
            Spot::Open => rule.open.is_some() && sky(),
        }
    }

    /// Whether `fits` allows this place, or nobody can tell.
    fn allowed(&self, places: &[&str], spot: &Spot, item: &Item<'_>) -> bool {
        let has = |k: &str| places.contains(&k);
        let outdoor = places.iter().any(|p| SITES.contains(p));
        let indoor = |p: &&str| !SITES.contains(p) && *p != "outside";
        let covered = self.scene.covered(item);
        if has("anywhere") {
            return true;
        }
        match spot {
            Spot::Room(i) => {
                let kinds = &self.kinds[*i];
                let open = |k: &&str| SITES.contains(k) || matches!(*k, "cave" | "canyon");
                has("inside")
                    || kinds.iter().any(|k| has(k))
                    || has("outside") && (covered < 3 || kinds.iter().any(open))
                    || kinds.is_empty() && (places.iter().any(indoor) || outdoor && covered < 3)
            }
            Spot::Site(i) => {
                let kind = self.sites[*i].kind;
                has("outside") || has(kind) || covered > 0 || !outdoor && self.rooms.is_empty()
            }
            Spot::Open => {
                let known = self.sites.iter().any(|s| has(s.kind));
                has("outside")
                    || covered > 0
                    || outdoor && !known
                    || !outdoor && self.rooms.is_empty()
            }
        }
    }

    /// The first of some places that this scene has, the closest one of it.
    fn better(&self, places: &[&str], p: Vec3) -> String {
        let far = |z: &Zone| z.at.distance_squared(p);
        for place in places {
            let sites = self.sites.iter().filter(|s| s.kind == *place);
            let sites = sites.map(|s| &s.zone);
            let rooms = self.rooms.iter().zip(&self.kinds);
            let rooms = rooms.filter(|(_, k)| k.contains(place)).map(|(r, _)| r);
            let next = sites.chain(rooms).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(z) = next {
                return format!("in {} (line {})", z.name, z.line);
            }
        }
        match places.first().copied() {
            Some(p @ ("inside" | "outside")) => p.to_owned(),
            Some(p) => format!("in a {}", title(p)),
            None => "elsewhere".into(),
        }
    }
}
