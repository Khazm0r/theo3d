//! Find the places that `marks` asks for and look after those of `mark`.
//! Every place is one that a person reaches from the start, dry, level and
//! free of things. Among them the best one by the rules of its kind is taken,
//! then the next one with some distance to it.
mod net;
mod parts;
mod patrol;
use super::super::marks::{Kind, Mark, Marks, Order, Single, Wish};
use super::body::PERSON;
use super::fit::{Site, VILLAGE};
use super::*;
use net::{Field, Net, Place, Rooms};
use parts::Parts;
use std::f64::consts::TAU;

/// Places of the open land and of each room to choose from.
const OUTSIDE: usize = 900;
const SPACE: usize = 160;
const ROOM: usize = 14;
/// Somebody seen from the start is a dot from here on.
const EYE: f64 = 1.6;
/// More than any two rooms differ, so that all have one mark before a second.
const ROUND: f64 = 4.;

/// Even numbers in 0..1, the same for the same question.
pub(super) fn chance(seed: u32, a: u32, b: u32) -> f64 {
    let mut x = seed ^ a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b).rotate_left(13);
    for _ in 0..2 {
        x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
        x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
    }
    f64::from(x ^ (x >> 15)) / 4_294_967_296.
}
fn flat(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
/// The turn that lets the front, -Y, look along a direction.
pub(super) fn facing(d: Vec3) -> f64 {
    let turn = libm::atan2(d.x, -d.y).to_degrees();
    if turn < 0. { turn + 360. } else { turn }
}
/// Distance to a line in the plane, and how far along it that is.
pub(super) fn beside(p: Vec3, line: &[[f64; 2]]) -> (f64, f64) {
    let mut best = (f64::INFINITY, 0.);
    let mut run = 0.;
    for pair in line.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0].hypot(d[1]).max(1e-9);
        let t = (((p.x - a[0]) * d[0] + (p.y - a[1]) * d[1]) / long).clamp(0., long);
        let far = (p.x - a[0] - d[0] * t / long).hypot(p.y - a[1] - d[1] * t / long);
        if far < best.0 {
            best = (far, run + t);
        }
        run += long;
    }
    best
}

/// A place to choose, with what the rules ask for.
#[derive(Clone)]
struct Spot {
    place: Option<Place>,
    at: Vec3,
    /// Metres from the start.
    dist: f64,
    room: Option<usize>,
    site: Option<usize>,
    /// Share of the directions with a wall or tree close by.
    cover: f64,
    /// Mean free sight, 0 to 1 for 40 m and more.
    view: f64,
    /// Metres to the next upright thing and the direction away from it.
    wall: f64,
    front: Vec3,
    /// Nobody walks on from here, a way ends.
    tip: bool,
    /// Metres to the rim of the next path and to the next building.
    path: f64,
    house: f64,
    /// That building is a home, not a ruin or a guard house.
    home: bool,
}

/// What the scene means, for all rules.
struct World<'a> {
    net: Net<'a>,
    zones: &'a [Zone],
    parts: Parts,
    kinds: Vec<Vec<&'static str>>,
    sites: Vec<Site>,
    /// Buildings in which people live, by the index of their rooms.
    home: Vec<bool>,
    /// The height of the entrance of each room's building.
    ground: Vec<f64>,
    start: Vec3,
    longest: f64,
    /// Neither a path nor a building gives the land a middle.
    wild: bool,
}

const DAILY: [&str; 12] = [
    "living",
    "dining",
    "kitchen",
    "tavern",
    "bedroom",
    "bath",
    "church",
    "workshop",
    "library",
    "study",
    "barn",
    "greenhouse",
];
const GUARDED: [&str; 5] = ["guard", "treasury", "crypt", "throne", "cave"];

fn within(z: &Zone, p: Vec3) -> bool {
    let [x, y] = z.local(p);
    x.abs() <= 0.5 * z.size.x && y.abs() <= 0.5 * z.size.y
}

/// The part of a scene that one `marks` line is about.
#[derive(Clone, Default)]
struct Region {
    area: Option<[f64; 4]>,
    rooms: Option<Vec<usize>>,
    site: Option<usize>,
    /// A village holds other sites.
    village: Option<Zone>,
}
impl Region {
    fn holds(&self, s: &Spot) -> bool {
        let p = s.at;
        self.area
            .is_none_or(|[a, b, c, d]| p.x >= a && p.y >= b && p.x <= c && p.y <= d)
            && (self.rooms.as_ref()).is_none_or(|r| s.room.is_some_and(|i| r.contains(&i)))
            && match &self.village {
                Some(z) => within(z, p),
                None => self.site.is_none_or(|i| s.site == Some(i)),
            }
    }
    fn whole(&self) -> bool {
        self.rooms.is_none() && self.site.is_none()
    }
}

/// A room, building, space or site by its name, also `House/Room`.
fn region(name: &str, zones: &[Zone], sites: &[Site]) -> Option<Region> {
    if let Some(i) = sites.iter().position(|s| s.zone.name == name) {
        return Some(Region {
            site: Some(i),
            village: (sites[i].kind == VILLAGE).then(|| sites[i].zone.clone()),
            ..Region::default()
        });
    }
    let own = |z: &Zone| match name.split_once('/') {
        Some((house, room)) => z.group == house && z.name == room,
        None => z.group == name,
    };
    let find = |f: &dyn Fn(&Zone) -> bool| -> Vec<usize> {
        (0..zones.len()).filter(|i| f(&zones[*i])).collect()
    };
    let mut rooms = find(&own);
    if rooms.is_empty() {
        rooms = find(&|z| z.name == name);
        rooms.truncate(1);
    }
    (!rooms.is_empty()).then(|| Region {
        rooms: Some(rooms),
        ..Region::default()
    })
}

fn finding(line: usize, at: Vec3, fix: impl Into<String>) -> Finding {
    Finding::new("mark", at, line, fix)
}

pub(super) fn find(scene: &Scene<'_>, zones: &[Zone], list: &mut Vec<Finding>) -> Marks {
    let order = &scene.input.facts.marks;
    let field = Field::new(scene, zones);
    let rooms = Rooms::new(zones);
    let (kinds, mut sites) = fit::meaning(scene, zones);
    sites.extend(scene.input.facts.known.villages.iter().cloned());
    let mut told = vec![];
    // The place of each line, and its region.
    let mut regions = vec![];
    for w in &order.wishes {
        let mut r = match &w.within {
            Some(name) => region(name, zones, &sites),
            None => Some(Region::default()),
        };
        if r.is_none() {
            let name = w.within.as_deref().unwrap_or("");
            let fix = format!("no room, building, space or site is called {name}");
            told.push(finding(w.line, Vec3::ZERO, fix));
        }
        if let Some(r) = &mut r {
            r.area = w.area;
        }
        regions.push(r);
    }
    let singles = place_singles(&field, zones, &sites, order, &mut told);
    let own = singles.iter().find(|(s, _)| s.kind == Kind::Start);
    let mut net = Net::new(&field, &rooms, own.map(|s| s.1));
    let mut wish = order.wishes.iter().zip(&regions);
    let wish = wish.find(|(w, r)| w.counts[0] > 0 && r.is_some());
    let chosen = match own {
        Some((s, at)) => Some((*at, s.yaw)),
        None => {
            let seed = wish.map_or(1, |w| w.0.seed);
            let region = wish.and_then(|w| w.1.clone()).unwrap_or_default();
            starts(&net, zones, &sites, &region, seed)
        }
    };
    let Some((start, yaw)) = chosen else {
        let line = order.wishes.first().map(|w| w.line);
        let line = line.or(order.singles.first().map(|s| s.line)).unwrap_or(0);
        let fix = "nobody can stand here, marks need a ground or floor with collision";
        told.push(finding(line, Vec3::ZERO, fix));
        list.extend(told);
        return Marks::default();
    };
    net.begin(start);
    let world = World::new(net, zones, kinds, sites, start);
    let mut found = Search {
        world: &world,
        marks: Marks::default(),
        spots: vec![],
        rooms: vec![],
        told,
    };
    found.singles(&singles);
    if own.is_none() && wish.is_some() {
        let spot = world.spot_at(start);
        let yaw = yaw.unwrap_or_else(|| facing(spot.view_way(&world)));
        found.add(Kind::Start, &spot, yaw, None);
    }
    for (w, r) in order.wishes.iter().zip(&regions) {
        if let Some(r) = r {
            found.wish(w, r);
        }
    }
    found.beats(order);
    found.settle();
    list.append(&mut found.told);
    found.marks
}

/// Where the lines of the author stand, before anything is measured.
fn place_singles<'o>(
    field: &Field<'_>,
    zones: &[Zone],
    sites: &[Site],
    order: &'o Order,
    told: &mut Vec<Finding>,
) -> Vec<(&'o Single, Vec3)> {
    let mut list = vec![];
    for s in &order.singles {
        let mut at = s.at;
        let mut floor = None;
        if let Some(name) = &s.within {
            let Some(r) = region(name, zones, sites) else {
                let fix = format!("no room, building, space or site is called {name}");
                told.push(finding(s.line, s.at, fix));
                continue;
            };
            let zone = match (&r.site, &r.rooms) {
                (Some(i), _) => &sites[*i].zone,
                (_, Some(all)) => &zones[all[0]],
                _ => continue,
            };
            at = zone.point(s.at.x, s.at.y, s.at.z);
            floor = r.rooms.is_some().then_some(zone.at.z);
        }
        // Without a height the feet stand on the ground or on the floor.
        let deep = field.scene.input.bounds.max.z - field.scene.input.bounds.min.z + 4.;
        let top = field.scene.input.bounds.max.z + 1.;
        let z = match floor {
            Some(z) => field.hall.ground(at.with_z(z + s.at.z + 0.6), 3.5, false),
            None if s.high => (field.hall.ground(at.with_z(at.z + 0.35), 0.8, false))
                .filter(|z| (z - at.z).abs() < 0.35),
            None => (field.open(at.x, at.y).map(|p| p.z))
                .or_else(|| {
                    // Below a ceiling without a terrain: the lowest floor.
                    let inside = zones.iter().filter(|z| within(z, at));
                    let low = inside.map(|z| z.at.z).reduce(f64::min)?;
                    field.hall.ground(at.with_z(low + 1.), 4., false)
                })
                .or_else(|| field.hall.ground(at.with_z(top), deep, false)),
        };
        match z {
            Some(z) => list.push((s, at.with_z(z))),
            // Something may hang or lie on a table without a collision shape.
            None if s.high => list.push((s, at)),
            None => {
                let fix = "there is no ground or floor below this mark";
                told.push(finding(s.line, at, fix));
            }
        }
    }
    list
}

/// A good place to begin: the outer end of a path, the place of the camera,
/// the mouth of a cave, the front of a house.
fn starts(
    net: &Net<'_>,
    zones: &[Zone],
    sites: &[Site],
    region: &Region,
    seed: u32,
) -> Option<(Vec3, Option<f64>)> {
    let input = net.field.scene.input;
    let mut list: Vec<(f64, Vec3, Option<Vec3>)> = vec![];
    let main = net.mainland();
    let middles = zones.iter().chain(sites.iter().map(|s| &s.zone));
    let middles: Vec<_> = middles.map(|z| z.at).collect();
    let sum = middles.iter().fold(Vec3::ZERO, |a, b| a + *b);
    let camera = point(input.job.view);
    let limited = |p: Vec3, room: Option<usize>| {
        let spot = Spot::plain(p, room, site_at(sites, p));
        region.holds(&spot)
    };
    if let (Some(main), Some(span)) = (&main, net.span()) {
        let center = if middles.is_empty() {
            Vec3::new(0.5 * (span[0] + span[2]), 0.5 * (span[1] + span[3]), 0.)
        } else {
            sum / middles.len() as f64
        };
        let half = 0.5 * (span[2] - span[0]).min(span[3] - span[1]);
        // Not at the very edge of the world.
        let rim = 0.04 * 2. * half;
        let inner = |p: [f64; 2]| {
            [
                p[0].clamp(span[0] + rim, span[2] - rim),
                p[1].clamp(span[1] + rim, span[3] - rim),
            ]
        };
        let mut add = |score: f64, p: [f64; 2], to: Option<Vec3>| {
            let at = net.ashore(inner(p), main);
            let at = at.filter(|q| (q.x - p[0]).hypot(q.y - p[1]) < 12f64.max(2. * rim));
            list.extend(at.map(|at| (score, at, Some(to.unwrap_or(center)))));
        };
        for w in &input.facts.ways {
            let n = w.points.len();
            for (end, next) in [(0, 3.min(n - 1)), (n - 1, n.saturating_sub(4))] {
                let p = w.points[end];
                let far = (p[0] - center.x).hypot(p[1] - center.y) / half;
                let q = w.points[next];
                add(0.6 + 1.2 * far.min(1.), p, Some(Vec3::new(q[0], q[1], 0.)));
            }
        }
        add(1., [camera.x, camera.y], None);
        for i in 0..8 {
            let (s, c) = libm::sincos(f64::from(i) * TAU / 8.);
            add(
                0.2,
                [center.x + 0.7 * half * c, center.y + 0.7 * half * s],
                None,
            );
        }
        if let Some([a, b, c, d]) = region.area {
            add(0.1, [0.5 * (a + c), 0.5 * (b + d)], None);
        }
        if let Some(i) = region.site {
            let z = &sites[i].zone;
            add(0.1, [z.at.x, z.at.y - 0.4 * z.size.y], Some(z.at));
        }
    }
    // Without open land, or where the line asks for a room.
    let doors = input.zones.iter().filter(|z| z.name == "entrance");
    let doors = doors.map(|z| {
        let first = zones.iter().find(|r| r.group == z.group);
        (0.9, z.at, first.map(|r| r.at))
    });
    let mouth = |r: &Zone| {
        let small = r.size.x.min(r.size.y);
        let y = -0.5 * r.size.y + 1.2f64.max(0.08 * r.size.y).min(0.4 * small);
        r.point(0., y, 0.)
    };
    // A canyon and the cave behind it are entered at their outer end.
    let middle = sum / middles.len().max(1) as f64;
    let outer = zones
        .iter()
        .map(|r| flat(mouth(r), middle))
        .fold(1., f64::max);
    let mouths = zones.iter().map(|r| {
        let p = mouth(r);
        let score = if r.group.is_empty() { 0.35 } else { 0.05 };
        (score + 0.5 * flat(p, middle) / outer, p, Some(r.at))
    });
    let inside = main.is_none() || !region.whole();
    list.extend(doors.chain(mouths).filter(|_| inside));
    // The best one that has room for somebody.
    let mut order: Vec<_> = (list.into_iter().enumerate())
        .map(|(i, l)| (l.0 + 0.25 * chance(seed, 77, i as u32), l.1, l.2))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    for wide in [0.7, 0.4] {
        for (_, p, to) in &order {
            let around = (0..90).map(|i| {
                let (s, c) = libm::sincos(f64::from(i) * 2.4);
                let r = 0.32 * f64::from(i).sqrt();
                *p + Vec3::new(c * r, s * r, 1.)
            });
            for q in around {
                let Some(z) = net.field.hall.ground(q, 3., false) else {
                    continue;
                };
                let at = q.with_z(z);
                let room = net.rooms.at(at, 0.);
                if limited(at, room) && net.field.free(at, wide) && net.field.slope(at, 0.5) < 0.45
                {
                    let yaw = to.map(|t| t - at).filter(|d| d.x.hypot(d.y) > 0.5);
                    return Some((at, yaw.map(facing)));
                }
            }
        }
    }
    None
}

fn site_at(sites: &[Site], p: Vec3) -> Option<usize> {
    let area = |i: &usize| sites[*i].zone.size.x * sites[*i].zone.size.y;
    let all = (0..sites.len()).filter(|i| sites[*i].kind != VILLAGE && within(&sites[*i].zone, p));
    all.min_by(|a, b| area(a).total_cmp(&area(b)))
}

impl Spot {
    fn plain(at: Vec3, room: Option<usize>, site: Option<usize>) -> Self {
        Self {
            place: None,
            at,
            dist: 0.,
            room,
            site,
            cover: 0.,
            view: 0.,
            wall: 9.,
            front: Vec3::ZERO,
            tip: false,
            path: 99.,
            house: 99.,
            home: false,
        }
    }
    /// Towards the longest free sight.
    fn view_way(&self, world: &World<'_>) -> Vec3 {
        self.outlook(world, 60., Vec3::ZERO)
    }
    /// Where somebody would come from, if a wall does not stand there.
    fn watch_way(&self, world: &World<'_>) -> Vec3 {
        let way = (world.start - self.at).with_z(0.).normalize_or_zero();
        self.outlook(world, 14., way * 5.)
    }
    fn outlook(&self, world: &World<'_>, reach: f64, rather: Vec3) -> Vec3 {
        let eye = self.at + Vec3::Z * EYE;
        let ray = |i: u32| {
            let (s, c) = libm::sincos(f64::from(i) * TAU / 16.);
            let d = Vec3::new(c, s, 0.);
            let hit = world.net.field.meets(eye, d, reach);
            (hit.map_or(reach, |h| h.0) + d.dot(rather), d)
        };
        let all = (0..16).map(ray);
        let best = all.reduce(|a, b| if b.0 > a.0 + 0.5 { b } else { a });
        best.map_or(-Vec3::Y, |b| b.1)
    }
}

impl<'a> World<'a> {
    fn new(
        net: Net<'a>,
        zones: &'a [Zone],
        kinds: Vec<Vec<&'static str>>,
        sites: Vec<Site>,
        start: Vec3,
    ) -> Self {
        let mut home = vec![false; zones.len()];
        let mut ground = vec![0.; zones.len()];
        let mut houses = BTreeMap::<&str, Vec<usize>>::new();
        for (i, z) in zones.iter().enumerate() {
            if !z.group.is_empty() {
                houses.entry(&z.group).or_default().push(i);
            } else {
                ground[i] = z.at.z;
            }
        }
        for (name, rooms) in houses {
            let has = |all: &[&str]| {
                let n = rooms
                    .iter()
                    .filter(|i| kinds[**i].iter().any(|k| all.contains(k)));
                n.count()
            };
            let door = net.field.scene.input.zones.iter();
            let door = door
                .filter(|z| z.group == name && z.name == "entrance")
                .map(|z| z.at.z);
            let low = door.chain(rooms.iter().map(|i| zones[*i].at.z)).next();
            for i in &rooms {
                home[*i] = has(&DAILY) > 0 && has(&GUARDED) == 0;
                ground[*i] = low.unwrap_or(0.);
            }
        }
        let parts = Parts::new(&net, zones, &kinds, start);
        let wild =
            net.field.scene.input.facts.ways.is_empty() && zones.iter().all(|z| z.group.is_empty());
        Self {
            net,
            zones,
            parts,
            kinds,
            sites,
            home,
            ground,
            start,
            longest: 1.,
            wild,
        }
        .measured()
    }
    fn measured(mut self) -> Self {
        let far = self.net.places().map(|p| self.net.dist(p));
        self.longest = far.filter(|d| d.is_finite()).fold(1., f64::max);
        self
    }
    fn is(&self, room: Option<usize>, kind: &str) -> bool {
        room.is_some_and(|r| self.kinds[r].contains(&kind))
    }
    /// In a village: before and in the houses of its people and on their
    /// fields, not in a dungeon below them.
    fn peaceful(&self, at: Vec3, room: Option<usize>) -> bool {
        let mut villages = self.sites.iter().filter(|s| s.kind == VILLAGE);
        villages.any(|v| {
            let own = |name: &str| {
                let rest = name.strip_prefix(&v.zone.name);
                rest.is_some_and(|n| n.starts_with('_'))
            };
            let near = || within(&v.zone, at);
            match room {
                Some(r) => own(&self.zones[r].group) || self.home[r] && near(),
                None => {
                    let field = |i: usize| own(&self.sites[i].zone.name);
                    near() || site_at(&self.sites, at).is_some_and(field)
                }
            }
        })
    }
    fn site(&self, s: &Spot) -> &'static str {
        s.site.map_or("", |i| self.sites[i].kind)
    }
    fn difficulty(&self, dist: f64) -> f64 {
        let share = if dist.is_finite() {
            dist / self.longest
        } else {
            1.
        };
        (share.clamp(0., 1.) * 100.).round() / 100.
    }
    /// The start and other places that are not one of the grid.
    fn spot_at(&self, at: Vec3) -> Spot {
        let mut spot = Spot::plain(at, self.net.rooms.at(at, 0.2), site_at(&self.sites, at));
        spot.place = self.net.reaches(at, 1.);
        spot.dist = spot.place.map_or(f64::INFINITY, |p| self.net.dist(p));
        self.look(&mut spot);
        spot
    }
    /// All that the rules want to know about a place.
    fn look(&self, s: &mut Spot) {
        let field = self.net.field;
        let mut cover = 0;
        let mut view = 0.;
        for i in 0..16 {
            let (y, x) = libm::sincos((f64::from(i) + 0.5) * TAU / 16.);
            let d = Vec3::new(x, y, 0.);
            let far = field
                .meets(s.at + Vec3::Z * 1.1, d, 40.)
                .map_or(40., |h| h.0);
            cover += usize::from(far < 4.5);
            view += far / 640.;
            if far < s.wall {
                s.wall = far;
                s.front = -d;
            }
        }
        (s.cover, s.view) = (cover as f64 / 16., view);
        for w in &field.scene.input.facts.ways {
            s.path = s
                .path
                .min((beside(s.at, &w.points).0 - 0.5 * w.width).max(0.));
        }
        if s.room.is_none() {
            for (i, z) in self
                .zones
                .iter()
                .enumerate()
                .filter(|(_, z)| !z.group.is_empty())
            {
                let [x, y] = z.local(s.at);
                let out = |v: f64, w: f64| (v.abs() - 0.5 * w).max(0.);
                let far = out(x, z.size.x).hypot(out(y, z.size.y));
                if far < s.house {
                    (s.house, s.home) = (far, self.home[i]);
                }
            }
        }
    }

    /// A choice of the places in a region, spread by chance.
    fn gather(&self, region: &Region, seed: u32) -> Vec<Spot> {
        let mut outside = vec![];
        let mut rooms = BTreeMap::<usize, Vec<(Place, f64)>>::new();
        let span = self.net.span();
        for (i, place) in self.net.places().enumerate() {
            let at = self.net.at(place);
            let luck = chance(seed, 5, i as u32);
            match self.net.room(place) {
                Some(r) => rooms.entry(r).or_default().push((place, luck)),
                None => {
                    // The last metres of the world belong to nobody.
                    let edge = span.is_some_and(|[a, b, c, d]| {
                        let rim = 0.03 * (c - a).min(d - b);
                        at.x < a + rim || at.y < b + rim || at.x > c - rim || at.y > d - rim
                    });
                    let site = site_at(&self.sites, at);
                    if !edge && region.holds(&Spot::plain(at, None, site)) {
                        outside.push((place, luck));
                    }
                }
            }
        }
        let mut chosen = vec![];
        let mut take = |mut all: Vec<(Place, f64)>, n: usize| {
            // The far end of a room or cave is always worth a look.
            let far = |p: &(Place, f64)| self.net.dist(p.0);
            let last = all.iter().copied().max_by(|a, b| far(a).total_cmp(&far(b)));
            all.sort_by(|a, b| a.1.total_cmp(&b.1));
            all.truncate(n);
            chosen.extend(all.into_iter().chain(last).map(|p| p.0));
        };
        take(outside, OUTSIDE);
        // Hundreds of rooms share the work.
        let few = (4000 / rooms.len().max(1)).clamp(4, ROOM);
        for (r, all) in rooms {
            let size = self.zones[r].size;
            let large = size.x * size.y > 250.;
            take(all, if large { SPACE } else { few });
        }
        let spot = |place: Place| {
            let at = self.net.at(place);
            let mut s = Spot::plain(at, self.net.room(place), site_at(&self.sites, at));
            s.place = Some(place);
            s.dist = self.net.dist(place);
            s
        };
        let list: Vec<_> = chosen.into_iter().map(spot).collect();
        let list: Vec<_> = list.into_iter().filter(|s| region.holds(s)).collect();
        let ends = self.ends(&list);
        let n = list.len();
        let seen = theo_geom::try_parts(
            list.into_iter().zip(ends),
            n * 100,
            |_| 1,
            |_, (mut s, tip)| {
                let field = self.net.field;
                let good =
                    field.free(s.at, 0.42) && field.slope(s.at, 0.5) < 0.4 && !field.perched(s.at);
                s.tip = tip;
                if good {
                    self.look(&mut s);
                }
                Ok::<_, std::convert::Infallible>(good.then_some(s))
            },
        );
        let seen = seen.unwrap_or_else(|e| match e {});
        seen.into_iter().flatten().collect()
    }
    /// Which places lie at the end of a way: nothing around is farther.
    fn ends(&self, list: &[Spot]) -> Vec<bool> {
        let mut squares = HashMap::<[i32; 2], Vec<usize>>::new();
        let key = |p: Vec3| [p.x, p.y].map(|v| (v / 7.).floor() as i32);
        for (i, s) in list.iter().enumerate() {
            squares.entry(key(s.at)).or_default().push(i);
        }
        let end = |s: &Spot| {
            let [x, y] = key(s.at);
            let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, y + j]));
            let near = near.filter_map(|k| squares.get(&k)).flatten();
            let near = near.map(|i| &list[*i]);
            let near: Vec<_> = near
                .filter(|o| flat(o.at, s.at) < 7. && (o.at.z - s.at.z).abs() < 2.)
                .collect();
            near.len() > 2 && near.iter().all(|o| o.dist <= s.dist + 0.8)
        };
        list.iter().map(end).collect()
    }

    /// Whether somebody at the start sees somebody here.
    fn seen(&self, at: Vec3) -> bool {
        let eye = self.start + Vec3::Z * EYE;
        [0.9, 1.7].iter().any(|h| {
            let way = at + Vec3::Z * *h - eye;
            let long = way.length();
            self.net.field.meets(eye, way / long, long - 0.2).is_none()
        })
    }

    /// How well a place suits a kind of mark. None if it is out of question.
    fn score(&self, kind: Kind, s: &Spot, asked: bool) -> Option<f64> {
        let quiet = matches!(kind, Kind::Enemy | Kind::Camp | Kind::Treasure);
        if quiet && !asked && self.peaceful(s.at, s.room) {
            return None;
        }
        let part = self.parts.get(s.room).filter(|p| p.large);
        // In a large building the way through it counts, not that to it.
        let far = part.map_or((s.dist / self.longest).min(1.), |p| p.share);
        let site = self.site(s);
        let room = |all: &[(&str, f64)]| {
            let known = all.iter().filter(|(k, _)| self.is(s.room, k));
            known.map(|k| k.1).reduce(f64::max).unwrap_or(0.)
        };
        let inside = s.room.is_some_and(|r| !self.zones[r].group.is_empty());
        let up = s.room.map_or(0., |r| self.zones[r].at.z - self.ground[r]);
        let home = s.room.is_some_and(|r| self.home[r]);
        // Far out in an empty field nobody finds anything.
        let known = s.room.is_some() || s.site.is_some() || self.wild;
        let lonely = if known {
            0.
        } else {
            1.6 * ((s.path.min(s.house) - 30.) / 50.).clamp(0., 1.) * (1. - 0.5 * s.cover)
        };
        // People do not live beside a camp of robbers.
        let near_home = s.home && s.house < 15.;
        let score = match kind {
            Kind::Start => 0.,
            Kind::Treasure => {
                if site == "market" && !asked {
                    return None;
                }
                let close = if s.wall < 1.1 { 0.5 } else { 0. };
                let rooms = room(&[
                    ("treasury", 2.6),
                    ("crypt", 1.4),
                    ("store", 1.3),
                    ("cave", 0.5),
                    ("throne", 0.6),
                    ("library", 0.5),
                    ("study", 0.6),
                    ("bedroom", 0.5),
                    ("guard", 0.4),
                    ("barn", 0.4),
                    ("tavern", -0.5),
                ]);
                let floor = if up.abs() > 1.5 { 0.6 } else { 0. };
                let hidden = 1.3 * s.cover + if s.tip { 0.8 } else { 0. };
                let away = 0.5 * (s.path / 25.).min(1.);
                let place = if site == "graveyard" { 0.4 } else { 0. };
                // The purpose of a room decides less where many can be chosen.
                let rooms = match part {
                    Some(p) => 0.5 * rooms + p.hoard(),
                    None => rooms,
                };
                1.2 * far
                    + close
                    + rooms
                    + floor
                    + hidden
                    + away
                    + place
                    + if inside { 0.5 } else { 0. }
            }
            Kind::Enemy => {
                if site == "market" && !asked {
                    return None;
                }
                let rooms = room(&[
                    ("guard", 2.2),
                    ("crypt", 1.3),
                    ("treasury", 0.9),
                    ("throne", 0.8),
                    ("cave", 0.4),
                ]);
                let place = match site {
                    "camp" => 1.4,
                    "graveyard" | "forest" => 0.8,
                    "farm" | "garden" => -0.8,
                    _ => 0.,
                };
                let ambush = if (3. ..16.).contains(&s.path) {
                    0.5
                } else {
                    0.
                };
                let peace = if home && !asked { 1.8 } else { 0. }
                    + if near_home && !asked { 1.2 } else { 0. };
                let rooms = match part {
                    Some(p) => 0.3 * rooms + p.guard(),
                    None => rooms,
                };
                0.6 * far + rooms + place + ambush + 0.4 * s.cover - peace
            }
            Kind::Camp => {
                if site == "market" && !asked || s.path < 3. {
                    return None;
                }
                let place = match site {
                    "camp" => 2.5,
                    "forest" => 0.8,
                    _ => 0.,
                };
                let quiet = 0.6 * (s.path / 20.).min(1.);
                let peace = if s.home && s.house < 30. && !asked {
                    1.6
                } else {
                    0.
                };
                let peace = peace + if home && !asked { 2.5 } else { 0. };
                0.7 * far + place + room(&[("guard", 1.)]) + quiet + 0.5 * s.cover - peace
            }
            Kind::Point => {
                let place = if site.is_empty() { 0. } else { 1.4 };
                let rooms = room(&[
                    ("throne", 1.5),
                    ("church", 1.4),
                    ("crypt", 1.2),
                    ("library", 1.),
                    ("greenhouse", 1.),
                    ("treasury", 0.8),
                    ("workshop", 0.6),
                ]);
                let rise = ((s.at.z - self.start.z) / 8.).clamp(-0.5, 1.);
                let view = if s.room.is_none() {
                    s.view * (0.6 + rise)
                } else {
                    0.
                };
                place + rooms + view + 0.3 * far + if s.tip { 0.2 } else { 0. }
            }
            Kind::Rest => {
                let place = match site {
                    "camp" => 1.2,
                    "garden" | "yard" => 0.8,
                    "market" => 0.4,
                    "graveyard" => -0.6,
                    _ => 0.,
                };
                let rooms = room(&[
                    ("tavern", 1.8),
                    ("bedroom", 0.9),
                    ("dormitory", 0.9),
                    ("living", 0.8),
                    ("church", 0.6),
                    ("dining", 0.4),
                    ("treasury", -1.),
                    ("crypt", -1.),
                    ("guard", -0.8),
                ]);
                let near = if (0.8..12.).contains(&s.path) {
                    0.7
                } else {
                    0.
                };
                let middle = 1. - (2. * far - 1.).abs();
                place + rooms + near + 0.5 * middle + 0.6 * s.cover.min(0.6)
            }
        };
        Some(score - lonely)
    }
}

struct Search<'a> {
    world: &'a World<'a>,
    marks: Marks,
    /// The place and room of each mark.
    spots: Vec<Spot>,
    rooms: Vec<Option<usize>>,
    told: Vec<Finding>,
}

impl Search<'_> {
    fn name(&self, kind: Kind) -> String {
        if kind == Kind::Start {
            return "Start".into();
        }
        let order = &self.world.net.field.scene.input.facts.marks;
        let taken = |name: &str| {
            self.marks.list.iter().any(|m| m.name == name)
                || order.singles.iter().any(|m| m.name == name)
                || order.beats.iter().any(|m| m.name == name)
        };
        let own = |m: &&Mark| m.kind == kind;
        let first = 1 + self.marks.list.iter().filter(own).count();
        let names = (1..first + 2000).map(|i| format!("{}{i}", kind.title()));
        let free = names.into_iter().find(|n| !taken(n));
        free.unwrap_or_default()
    }
    fn add(&mut self, kind: Kind, s: &Spot, yaw: f64, name: Option<String>) -> usize {
        let world = self.world;
        let zone = s.room.map(|i| &world.zones[i]);
        self.marks.list.push(Mark {
            name: name.unwrap_or_else(|| self.name(kind)),
            kind,
            at: s.at,
            yaw: yaw.rem_euclid(360.),
            building: zone.map_or(String::new(), |z| z.group.clone()),
            room: zone.map_or(String::new(), |z| z.name.clone()),
            site: s
                .site
                .map_or(String::new(), |i| world.sites[i].zone.name.clone()),
            // Whoever guards the goal is as strong as anybody in the building.
            difficulty: world.difficulty(match world.parts.get(s.room) {
                Some(p) if p.goal => p.last,
                _ => s.dist,
            }),
            camp: None,
            route: None,
        });
        self.rooms.push(s.room);
        self.spots.push(s.clone());
        self.marks.list.len() - 1
    }

    /// Those of the author stay where they are, whatever is wrong with them.
    fn singles(&mut self, singles: &[(&Single, Vec3)]) {
        let world = self.world;
        let field = world.net.field;
        for (s, at) in singles {
            let spot = world.spot_at(*at);
            let front = if s.kind == Kind::Treasure && spot.wall < 1.5 {
                spot.front
            } else {
                spot.view_way(world)
            };
            let yaw = s.yaw.unwrap_or_else(|| facing(front));
            self.add(s.kind, &spot, yaw, Some(s.name.clone()));
            let mut tell = |fix: String, model: String| {
                let f = finding(s.line, *at, fix);
                self.told.push(Finding { model, ..f });
            };
            // Something to look at may be a statue, and a chest lies on a table.
            let body = !matches!(s.kind, Kind::Point | Kind::Treasure);
            let item = |i: usize| field.scene.name(&field.scene.items[i]);
            let within = match body {
                true => field.hall.touch(*at, PERSON).map(|t| t.0),
                false => None,
            };
            let within = within.or_else(|| {
                let shut = field.shut(*at)?;
                (s.kind != Kind::Point).then_some(shut)
            });
            if field.soaked(*at, 0.) && s.kind != Kind::Point {
                tell(
                    format!("{} stands in water, move it ashore", s.name),
                    String::new(),
                );
            } else if let Some(i) = within {
                let model = item(i);
                tell(
                    format!("{} stands in {model}, move it to free ground", s.name),
                    model,
                );
            } else if body && field.slope(*at, 0.4) > 0.75 {
                tell(
                    format!("the ground is too steep for {}", s.name),
                    String::new(),
                );
            } else if s.kind != Kind::Start {
                let far = if s.kind == Kind::Point { 3. } else { 1.5 };
                if world.net.reaches(*at, far).is_none() {
                    let fix = format!("nobody gets from the start to {}", s.name);
                    tell(fix + ", open a way or move it", String::new());
                }
            }
        }
    }

    fn wish(&mut self, w: &Wish, region: &Region) {
        let world = self.world;
        let mut spots = world.gather(region, w.seed);
        let asked = !region.whole();
        // Marks of the author in this part count.
        let own = |s: &Self, kind: Kind| {
            let all = s.marks.list.iter().zip(&s.spots);
            all.filter(|(m, spot)| m.kind == kind && region.holds(spot))
                .count()
        };
        let mut counts = w.counts;
        let members = 3 * counts[Kind::Camp as usize];
        counts[Kind::Enemy as usize] = counts[Kind::Enemy as usize].max(members);
        let routes = self.marks.routes.len();
        for kind in Kind::ALL.into_iter().skip(1) {
            let have = own(self, kind);
            let wanted = counts[kind as usize].saturating_sub(have);
            let made = self.several(kind, wanted, w, asked, &mut spots);
            if made < wanted {
                let (n, all) = (made + have, counts[kind as usize]);
                let what = kind.plural();
                let more = match kind {
                    Kind::Enemy if w.away.is_none() => {
                        "ask for fewer, or allow the sight of the start with away=METRES"
                    }
                    _ => "ask for fewer or for a larger part of the scene",
                };
                let fix = format!("only {n} of {all} {what} found a good place, {more}");
                self.told.push(finding(w.line, world.start, fix));
            }
        }
        let enemies = (0..self.marks.list.len())
            .filter(|i| self.marks.list[*i].kind == Kind::Enemy && region.holds(&self.spots[*i]));
        let mut anchors: Vec<_> = enemies.map(Some).collect();
        let mut ghosts = vec![];
        if anchors.is_empty() && w.routes > 0 {
            // A line without an enemy still has to run somewhere.
            let keep = (self.marks.clone(), self.spots.clone(), self.rooms.clone());
            self.several(Kind::Enemy, w.routes + 2, w, asked, &mut spots);
            ghosts = self.spots[keep.1.len()..].to_vec();
            (self.marks, self.spots, self.rooms) = keep;
            anchors = vec![None; ghosts.len()];
        }
        let made = self.patrols(w, region, &anchors, &ghosts, routes);
        if made < w.routes {
            let fix = format!(
                "only {made} of {} routes found a free way, ask for fewer or for more enemies",
                w.routes
            );
            self.told.push(finding(w.line, world.start, fix));
        }
    }

    /// Take the best places of a kind one after the other.
    fn several(
        &mut self,
        kind: Kind,
        n: usize,
        w: &Wish,
        asked: bool,
        spots: &mut Vec<Spot>,
    ) -> usize {
        if n == 0 {
            return 0;
        }
        let world = self.world;
        let salt = 11 + kind as u32;
        let mut list: Vec<(f64, Spot)> = (spots.iter().enumerate())
            .filter_map(|(i, s)| {
                let score = world.score(kind, s, asked)?;
                Some((score + 0.7 * chance(w.seed, salt, i as u32), s.clone()))
            })
            .collect();
        let hostile = matches!(kind, Kind::Enemy | Kind::Camp);
        // A long way in a wide land, a few steps in a small cave.
        let away = w.away.unwrap_or((0.14 * world.longest).clamp(6., 40.));
        let away = match kind {
            _ if hostile => away,
            Kind::Treasure => 0.6 * away,
            _ => 4.,
        };
        // As far from each other as the room for all of them allows.
        let area = list.iter().map(|(_, s)| s.at);
        let (lo, hi) = area.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| {
            (a.min(p), b.max(p))
        });
        let size = if list.is_empty() { Vec3::ZERO } else { hi - lo };
        let wide = (0.75 * (size.x * size.y / n as f64).sqrt()).clamp(3., 90.);
        let mut made = 0;
        for level in 0..7 {
            let gap = w.apart.unwrap_or(wide * libm::pow(0.68, f64::from(level)));
            let near = if w.away.is_some() {
                away
            } else {
                away * libm::pow(0.86, f64::from(level))
            };
            while made < n {
                let best = (list.iter().enumerate())
                    .filter(|(_, (_, s))| {
                        s.dist >= near && flat(s.at, world.start) >= 0.4 * near.min(away)
                    })
                    .filter_map(|(i, (score, s))| {
                        let loss = self.crowd(kind, s, gap, w.apart.is_some())?;
                        Some((score - loss, i))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                let Some((_, i)) = best else { break };
                let s = list.swap_remove(i).1;
                // In sight only as far away as the author says.
                if hostile && w.away.is_none() && world.seen(s.at) {
                    continue;
                }
                made += match kind {
                    Kind::Camp => usize::from(self.camp(&s)),
                    _ => {
                        let front = match kind {
                            Kind::Treasure | Kind::Rest if s.wall < 2.5 => s.front,
                            Kind::Enemy => s.watch_way(world),
                            _ => s.view_way(world),
                        };
                        self.add(kind, &s, facing(front), None);
                        1
                    }
                };
            }
            if made == n {
                break;
            }
        }
        // Nothing else may stand where something stands.
        let taken: Vec<_> = self.spots.iter().map(|s| s.at).collect();
        spots.retain(|s| taken.iter().all(|t| t.distance(s.at) > 0.9));
        made
    }

    /// What the marks around take from a place. None if one is too close.
    fn crowd(&self, kind: Kind, s: &Spot, gap: f64, exact: bool) -> Option<f64> {
        let world = self.world;
        let part = world.parts.at(s.room);
        let mut loss = match part {
            Some(p) => self.full(kind, p, s)?,
            None => 0.,
        };
        for ((m, o), room) in self.marks.list.iter().zip(&self.spots).zip(&self.rooms) {
            let far = o.at.distance(s.at);
            let same = m.kind == kind;
            let foe = |k: Kind| matches!(k, Kind::Enemy | Kind::Camp);
            let mut least = match (kind, m.kind) {
                _ if same => gap,
                (_, Kind::Start) => 3.,
                (Kind::Rest, k) | (k, Kind::Rest) if foe(k) => gap.min(18.),
                (Kind::Camp, _) | (_, Kind::Camp) => gap.min(12.),
                _ => (0.4 * gap).min(6.),
            };
            // Walls between two rooms do for metres.
            if !(exact && same) && (s.room.is_some() || room.is_some()) {
                least = if *room == s.room {
                    let size = s.room.map_or(Vec3::ONE, |r| world.zones[r].size);
                    // A guard stands beside what lies there.
                    let guard = foe(kind) != foe(m.kind) && !matches!(kind, Kind::Rest);
                    let most = if guard && m.kind != Kind::Rest {
                        1.8
                    } else {
                        9.
                    };
                    least.min(0.45 * size.x.max(size.y)).min(most)
                } else {
                    least.min(3.)
                };
            }
            if far < least.max(1.2) {
                return None;
            }
            // A cave has no doors, its marks only keep apart.
            if same && part.is_none() && s.room.is_some() && *room == s.room {
                loss += if kind == Kind::Treasure { 1.4 } else { 0.5 };
            }
            // One mark of interest for each place with a name.
            if same && kind != Kind::Enemy && s.site.is_some() && s.site == o.site {
                loss += 1.2;
            }
        }
        Some(loss)
    }

    /// What the marks of the same kind in a building take from a room. Every
    /// room gets one before any gets a second, and corridors come after rooms.
    fn full(&self, kind: Kind, p: usize, s: &Spot) -> Option<f64> {
        let world = self.world;
        let part = world.parts.get(s.room)?;
        let group = |r: Option<usize>| r.map(|r| &world.zones[r].group);
        let (mut own, mut house) = (0, 0);
        let mut loss = 0.;
        for (m, room) in self.marks.list.iter().zip(&self.rooms) {
            if m.kind != kind || group(*room) != group(s.room) {
                continue;
            }
            house += 1;
            let other = world.parts.at(*room);
            if other == Some(p) {
                own += 1;
            } else if let Some(near) = part.near.iter().find(|n| Some(n.0) == other) {
                loss += [0., 0.9, 0.6, 0.25][near.1];
            }
        }
        let treasure = kind == Kind::Treasure;
        if part.hall && treasure && own > 0 {
            return None;
        }
        // The next houses of a village first, a large one counts as several.
        let each = if treasure { 1.5 } else { 0.6 };
        loss += each * f64::from(house) / (part.rooms as f64 / 3.).max(1.);
        // A single hall holds more than a chamber.
        let room = if part.large {
            1.
        } else {
            (part.area / 90.).max(1.)
        };
        let round = f64::from(own) / room + if part.hall { 1. } else { 0. };
        // Large rooms far along the way are the first with a second one.
        loss += ROUND * round * (1.2 - 0.4 * part.share * part.wide.sqrt());
        // The first one lies at the goal.
        if treasure && part.goal && own == 0 {
            loss -= 2. * ROUND;
        }
        let hostile = matches!(kind, Kind::Enemy | Kind::Camp);
        if part.calm && part.large && hostile {
            loss += 2. * ROUND;
        }
        Some(loss)
    }

    /// A free level round with three enemies at its rim.
    fn camp(&mut self, s: &Spot) -> bool {
        let world = self.world;
        let field = world.net.field;
        if !field.free(s.at, 1.9) || field.slope(s.at, 1.6) > 0.2 {
            return false;
        }
        let key = |v: f64| (v * 50.).round() as i64 as u32;
        let turn = chance(key(s.at.x), 3, key(s.at.y)) * TAU;
        let mut around = vec![];
        for i in 0..12 {
            let angle = turn + f64::from(i) * TAU / 12.;
            let (y, x) = libm::sincos(angle);
            let out = Vec3::new(x, y, 0.);
            let p = s.at + out * (1.5 + 0.5 * chance(i as u32, 8, key(s.at.x)));
            let Some(p) = field.walk(s.at, p) else {
                continue;
            };
            let apart = |q: &(Spot, Vec3)| flat(q.0.at, p) > 2.2;
            let good = field.free(p, 0.42) && field.slope(p, 0.4) < 0.4 && !field.perched(p);
            if good && around.iter().all(apart) {
                let mut spot = Spot::plain(p, s.room, site_at(&world.sites, p));
                (spot.dist, spot.place) = (s.dist, s.place);
                (spot.path, spot.house) = (s.path, s.house);
                around.push((spot, out));
            }
            if around.len() == 3 {
                break;
            }
        }
        if around.len() < 3 {
            return false;
        }
        let camp = self.add(Kind::Camp, s, facing(-around[0].1), None);
        let name = self.marks.list[camp].name.clone();
        for (i, (spot, out)) in around.iter().enumerate() {
            // Two sit at the fire, one keeps watch.
            let look = if i == 0 { *out } else { -*out };
            let k = self.add(Kind::Enemy, spot, facing(look), None);
            self.marks.list[k].camp = Some(name.clone());
        }
        true
    }

    /// Those of one kind together, in the order of the script.
    fn settle(&mut self) {
        self.marks.list.sort_by_key(|m| m.kind as usize);
    }
}
