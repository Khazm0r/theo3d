//! Can a person walk to every room and along every path?
use super::body::{CELL, Gait, Hall, PERSON, Reach, Trouble};
use super::*;

/// Around a building, so that a way may lead past its corner.
const AROUND: f64 = 6.;
/// Square metres of floor that still make a room in a ruin.
const LEDGE: f64 = 1.;
/// Looser and looser bodies. The first one that gets there tells the cause.
const HELP: [Gait; 7] = [
    Gait {
        climb: 0.6,
        ..PERSON
    },
    Gait {
        ghost: true,
        ..PERSON
    },
    Gait {
        radius: 0.1,
        ..PERSON
    },
    Gait {
        tall: 0.9,
        ..PERSON
    },
    Gait {
        climb: 1.3,
        ..PERSON
    },
    Gait {
        radius: 0.1,
        tall: 0.9,
        climb: 1.3,
        ghost: false,
        aside: false,
    },
    Gait {
        radius: 0.1,
        tall: 0.9,
        climb: 1.3,
        ghost: true,
        aside: false,
    },
];

/// First on the grid alone. Between its points a looser body also climbs over
/// things that only stand in the way.
fn helpers(list: &[Gait]) -> impl Iterator<Item = Gait> + '_ {
    let all = [false, true].into_iter();
    all.flat_map(move |aside| list.iter().map(move |g| Gait { aside, ..*g }))
}

pub(super) fn loose(scene: &Scene<'_>, rooms: &[Zone]) -> Vec<bool> {
    let small = |i: &Item<'_>| {
        let size = i.bounds.max - i.bounds.min;
        size.max_element() < 8. && !rooms.iter().any(|r| i.bounds_hold(r))
    };
    let all = scene.items.iter();
    all.map(|i| !i.frame && !i.ground && small(i)).collect()
}
impl Item<'_> {
    /// A model around half of a room is its walls.
    fn bounds_hold(&self, r: &Zone) -> bool {
        let size = self.bounds.max - self.bounds.min;
        size.x * size.y > 0.5 * r.size.x * r.size.y
    }
}

/// Findings, and the rooms of ruins that lost their way or their floor.
pub(super) fn inspect(scene: &Scene<'_>, rooms: &[Zone]) -> (Vec<Finding>, Vec<Fallen>) {
    let hall = Hall::new(scene.input, loose(scene, rooms));
    if hall.is_empty() {
        return (vec![], vec![]);
    }
    let mut list = super::doors::inspect(scene, &hall);
    let walk = Walk { scene, hall };
    let (found, closed) = walk.houses();
    list.extend(found);
    for r in rooms.iter().filter(|r| r.group.is_empty()) {
        walk.space(r, &mut list);
    }
    let ways = &scene.input.facts.ways;
    let found = theo_geom::try_parts(
        ways.iter(),
        ways.len() * 2000,
        |w| w.points.len(),
        |_, w| {
            let mut list = vec![];
            walk.path(w, &mut list);
            Ok::<_, std::convert::Infallible>(list)
        },
    )
    .unwrap_or_else(|e| match e {});
    list.extend(found.into_iter().flatten());
    (list, closed)
}

/// Part of a room that one search reached, or that nothing reached yet.
fn within(r: &Reach, room: &Zone) -> Option<usize> {
    let near = |n: &&(usize, f64)| n.1.is_finite();
    r.nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            let [x, y] = room.local(n.at);
            x.abs() <= 0.5 * room.size.x
                && y.abs() <= 0.5 * room.size.y
                && (n.at.z - room.at.z).abs() <= 0.5
        })
        .map(|(i, n)| (i, n.at.distance_squared(room.at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .as_ref()
        .filter(near)
        .map(|n| n.0)
}

/// Metres from a point to a piece of a path.
fn aside(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long;
    let t = t.clamp(0., 1.);
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

struct Walk<'a> {
    scene: &'a Scene<'a>,
    hall: Hall<'a>,
}
impl Walk<'_> {
    /// From the entrance of each building to all of its rooms.
    fn houses(&self) -> (Vec<Finding>, Vec<Fallen>) {
        let zones = self.scene.input.zones;
        let mut groups: Vec<&str> = zones.iter().map(|z| z.group.as_str()).collect();
        groups.dedup();
        // No building tells anything about another one.
        let found = theo_geom::try_parts(
            groups.iter(),
            groups.len() * 2000,
            |_| 1,
            |_, group| Ok::<_, std::convert::Infallible>(self.house(group)),
        )
        .unwrap_or_else(|e| match e {});
        let (list, closed): (Vec<_>, Vec<_>) = found.into_iter().unzip();
        (list.concat(), closed.concat())
    }
    fn house(&self, group: &str) -> (Vec<Finding>, Vec<Fallen>) {
        let zones = self.scene.input.zones;
        let (mut list, mut closed) = (vec![], vec![]);
        let all: Vec<_> = zones.iter().filter(|z| z.group == group).collect();
        let rooms: Vec<_> = all.iter().filter(|z| z.name != "entrance").collect();
        let door = all.iter().find(|z| z.name == "entrance");
        let Some(first) = door.or(rooms.first().copied()) else {
            return (list, closed);
        };
        let reach = 1f64.max(0.4 * first.size.x.min(first.size.y));
        let Some(start) = self.hall.stand(first.at, reach, PERSON) else {
            // Without collision there is nothing to walk on.
            if self.hall.ground(first.at + Vec3::Z, 3., false).is_some() {
                let fix = "nobody can stand here, move the things away or add space";
                let mut f = Finding::new("blocked", first.at, first.line, fix);
                f.room.clone_from(&first.name);
                list.push(f);
            }
            return (list, closed);
        };
        let area = rooms.iter().map(|r| r.area(AROUND)).reduce(join);
        let Some(area) = area else {
            return (list, closed);
        };
        let person = self.hall.flood(start, area, PERSON);
        if person.full {
            return (list, closed);
        }
        // Upper floors and stairs of a ruin fall on purpose. Ways on its ground
        // floor are still looked at.
        let fallen = |r: &&&Zone| self.scene.input.facts.fallen(r);
        let (upper, others): (Vec<&Zone>, Vec<&Zone>) = rooms.iter().copied().partition(fallen);
        for r in upper {
            // The last step of a stair that ends in the air is no room.
            let left = person.nodes.iter().filter(|n| {
                let [x, y] = r.local(n.at);
                let inside = x.abs() <= 0.5 * r.size.x && y.abs() <= 0.5 * r.size.y;
                inside && (-0.15..=0.5).contains(&(n.at.z - r.at.z))
            });
            let left: Vec<_> = left.map(|n| n.at).collect();
            let wide = left.len() as f64 * CELL * CELL >= LEDGE;
            let far = |p: &Vec3| p.distance_squared(r.at);
            let stand = left.into_iter().filter(|_| wide);
            let stand = stand.min_by(|a, b| far(a).total_cmp(&far(b)));
            let floor = self.hall.ground(r.at + Vec3::Z * 0.3, 0.6, false);
            if stand.is_none() || floor.is_none() {
                let zone = (*r).clone();
                closed.push(Fallen { zone, stand });
            }
        }
        let mut lost: Vec<_> = (others.into_iter())
            .filter(|r| within(&person, r).is_none())
            .collect();
        for g in helpers(&HELP) {
            if lost.is_empty() {
                break;
            }
            let other = self.hall.flood(start, area, g);
            lost.retain(|r| {
                let Some(end) = within(&other, r) else {
                    return true;
                };
                match self.hall.trouble(person.beyond(&other.way(end))) {
                    Some(t) => list.push(self.explain(t, &r.name)),
                    None => return true,
                }
                false
            });
        }
        for r in lost {
            let land = self.hall.land_at([r.at.x, r.at.y]);
            let fix = if land.is_some_and(|z| z > r.at.z + 0.5 * r.size.z) {
                "the ground closes the way down, raise the house with at=x,y,z or leave out this room"
            } else {
                "no way leads here, open a doorway in one of its walls"
            };
            let mut f = Finding::new("unreachable", r.at, r.line, fix);
            f.room.clone_from(&r.name);
            list.push(f);
        }
        (list, closed)
    }

    fn explain(&self, t: Trouble, room: &str) -> Finding {
        let name = |i: usize| {
            let item = &self.scene.items[i];
            (item, self.scene.name(item))
        };
        let mut f = match t {
            // The hall knows doors only as they stand open.
            Trouble::Blocked(at, i) | Trouble::Narrow(at, _, i) if self.moves(i) => {
                let (item, model) = name(i);
                let fix = format!(
                    "{model} blocks the way when it is open, let it open to the other side or farther"
                );
                Finding {
                    model,
                    ..Finding::new("door", at, item.line, fix)
                }
            }
            Trouble::Blocked(at, i) => {
                let (item, model) = name(i);
                let fix = if self.hall.loose[i] {
                    format!("{model} stands in the way, move it aside or remove it")
                } else {
                    format!("{model} closes the way, leave a doorway 1 m wide and 2.1 m high")
                };
                Finding {
                    model,
                    ..Finding::new("blocked", at, item.line, fix)
                }
            }
            Trouble::Narrow(at, wide, i) => {
                let (item, model) = name(i);
                let more = say(0.8 - wide).max(0.05);
                let fix = format!("a person needs 0.75 m, move {model} {more} m aside or widen");
                Finding {
                    model,
                    size: vec![wide],
                    ..Finding::new("narrow", at, item.line, fix)
                }
            }
            Trouble::Low(at, high, i) => {
                let (item, model) = name(i);
                let more = say(2.1 - high).max(0.05);
                let fix = format!("a person needs 1.95 m, raise {model} by {more} m");
                Finding {
                    model,
                    size: vec![high],
                    ..Finding::new("low", at, item.line, fix)
                }
            }
            Trouble::Step(at, rise, i) => {
                let fix = "too high to walk up, add steps with colliders=1 ramp=true or lower it";
                let mut f = Finding::new("step", at, 0, fix);
                if let Some((item, model)) = i.map(name) {
                    (f.line, f.model) = (item.line, model);
                }
                f.size = vec![rise];
                f
            }
        };
        room.clone_into(&mut f.room);
        f
    }

    fn moves(&self, i: usize) -> bool {
        let model = self.scene.items[i].place.model;
        let usable = &self.scene.input.job.prototypes[model].usable;
        usable.iter().any(|u| u.way.stands())
    }

    /// Whether a place is the top of a bed or a chest, or belongs to the pool
    /// of a bath. Nobody has to get there.
    fn upon(&self, foot: Vec3, r: &Zone) -> bool {
        let on = self.hall.under(foot).filter(|i| self.hall.loose[*i]);
        on.is_some_and(|i| {
            let item = &self.scene.items[i];
            let size = item.bounds.max - item.bounds.min;
            foot.z - r.at.z > 0.3 && size.max_element() < 3.
                || self.scene.name(item).starts_with("Th_pool_")
        })
    }

    /// Something may divide a single space, such as a table across a cave.
    fn space(&self, r: &Zone, list: &mut Vec<Finding>) {
        let area = r.area(0.);
        let half = [0.5 * r.size.x, 0.5 * r.size.y];
        if half[0] * half[1] * 4. > 20_000. {
            return;
        }
        // Every place to stand on, in parts that belong together.
        let mut parts: Vec<Reach> = vec![];
        let step = 1f64.max(half[0].min(half[1]) / 12.);
        let n = half.map(|h| (h / step) as i32);
        let mut free = 0usize;
        for i in -n[0]..=n[0] {
            for j in -n[1]..=n[1] {
                let p = r.point(f64::from(i) * step, f64::from(j) * step, 1.);
                let Some(z) = self.hall.ground(p, 1.5, false) else {
                    continue;
                };
                let foot = Vec3::new(p.x, p.y, z);
                if !self.hall.fits(foot, PERSON) || self.upon(foot, r) {
                    continue;
                }
                free += 1;
                let known = parts.iter().any(|q| {
                    let near = |n: &body::Node| n.at.distance_squared(foot) < 2. * CELL * CELL;
                    q.nodes.iter().any(near)
                });
                if !known && parts.len() < 24 {
                    parts.push(self.hall.flood(foot, area, PERSON));
                }
            }
        }
        if free < 8 || parts.len() < 2 || parts.iter().any(|p| p.full) {
            return;
        }
        parts.sort_by_key(|p| std::cmp::Reverse(p.nodes.len()));
        let all: usize = parts.iter().map(|p| p.nodes.len()).sum();
        // Corners behind columns and steps up to a throne are no mistake.
        for part in parts[1..].iter().filter(|p| p.nodes.len() * 6 > all) {
            let start = parts[0].nodes[0].at;
            let goal = part.nodes[0].at;
            let found = helpers(&HELP[..5]).find_map(|g| {
                let other = self.hall.flood(start, area, g);
                let end = other
                    .nodes
                    .iter()
                    .position(|n| n.at.distance_squared(goal) < 2. * CELL * CELL)?;
                self.hall.trouble(parts[0].beyond(&other.way(end)))
            });
            if let Some(t) = found {
                list.push(self.explain(t, &r.name));
            }
        }
    }

    fn path(&self, w: &Course, list: &mut Vec<Finding>) {
        let margin = 0.5 * w.width + 3.;
        let ends = |k: usize, f: fn(f64, f64) -> f64| {
            w.points.iter().map(|p| p[k]).reduce(f).unwrap_or(0.)
        };
        let area = [
            ends(0, f64::min) - margin,
            ends(1, f64::min) - margin,
            ends(0, f64::max) + margin,
            ends(1, f64::max) + margin,
        ];
        // The highest ground below the sky, a path does not lead into a cellar.
        let floor = |p: [f64; 2]| {
            let from = Vec3::new(p[0], p[1], self.scene.input.bounds.max.z + 1.);
            let deep = self.scene.input.bounds.max.z - self.scene.input.bounds.min.z + 2.;
            let land = self.hall.land_at(p)?;
            self.hall
                .ground(from.with_z(land + 1.), deep, true)
                .map(|z| Vec3::new(p[0], p[1], z))
        };
        let Some(start) = w.points.iter().find_map(|p| {
            let p = floor(*p)?;
            self.hall.stand(p, 1., PERSON)
        }) else {
            return;
        };
        let close = |r: &Reach, p: [f64; 2]| {
            let reach = (0.5 * w.width).max(0.75);
            let near = |n: &body::Node| (n.at.x - p[0]).hypot(n.at.y - p[1]) < reach;
            r.nodes.iter().position(near)
        };
        // The last point tells whether the whole path can be walked.
        let Some(&last) = w.points.last() else {
            return;
        };
        // Most paths can, and then the ground far beside a long one is no help.
        let beside = |p: [f64; 2]| {
            let mut pairs = w.points.windows(2);
            pairs.any(|s| aside(p, s[0], s[1]) < margin)
        };
        if close(&self.hall.wander(start, area, PERSON, 1, beside), last).is_some() {
            return;
        }
        let person = self.hall.flood(start, area, PERSON);
        if person.full {
            return;
        }
        if close(&person, last).is_some() {
            return;
        }
        for g in helpers(&HELP) {
            let other = self.hall.flood(start, area, g);
            let way = close(&other, last).map(|end| other.way(end));
            if let Some(t) = way.and_then(|w| self.hall.trouble(person.beyond(&w))) {
                let mut f = self.explain(t, "");
                f.near = Some(w.line);
                if f.model.is_empty() || f.line == 0 {
                    f.line = w.line;
                }
                list.push(f);
                return;
            }
        }
        // Not even with help, so tell where it ends.
        for pair in w.points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.5).ceil().max(1.);
            for i in 0..=n as usize {
                let t = i as f64 / n;
                let p = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
                let Some(at) = floor(p).filter(|_| close(&person, p).is_none()) else {
                    continue;
                };
                let mut f = match self.hall.touch(at, PERSON) {
                    Some((i, _)) => self.explain(Trouble::Blocked(at, i), ""),
                    None if self.hall.burns(at) => {
                        let fix = "lava closes the way, lead the path around it or over a bridge";
                        Finding::new("blocked", at, w.line, fix)
                    }
                    None => {
                        let fix = "the ground is too steep or broken here, move the path or lower relief=";
                        Finding::new("blocked", at, w.line, fix)
                    }
                };
                f.near = (f.line != w.line).then_some(w.line);
                list.push(f);
                return;
            }
        }
    }
}
pub(super) fn join(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}
