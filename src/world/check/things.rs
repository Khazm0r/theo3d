//! Things in the air, in the floor, in a wall or in each other.
use super::*;
use crate::script::build::Nature;

/// A gap below this is a joint.
const TOUCH: f64 = 0.03;
/// Points of a thing to look at.
const POINTS: usize = 48;
/// Things of one line and model.
const COPIES: usize = 200;

/// Plants and boulders may hang over, sink in and grow through each other.
pub(super) fn built(from: &Located) -> bool {
    if from.parts.is_empty() {
        return from.nature == Nature::Built;
    }
    let straight = from.parts.iter().filter(|p| p.nature == Nature::Built);
    straight.count() * 2 > from.parts.len()
}

/// Whether an upper side lies right below or above a point.
fn above([a, b, c]: &[Vec3; 3], p: Vec3) -> bool {
    let turn = |a: &Vec3, b: &Vec3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let [u, v, w] = [turn(b, c), turn(c, a), turn(a, b)];
    let whole = u + v + w;
    whole > 1e-9
        && u.min(v).min(w) >= -1e-9
        && ((u * a.z + v * b.z + w * c.z) / whole - p.z).abs() < TOUCH
}

pub(super) fn inspect(
    scene: &Scene<'_>,
    rooms: &[Zone],
    memory: Option<&Memory<'_>>,
    tracks: &mut Vec<(usize, Track)>,
) -> Vec<Finding> {
    // One entry for each thing, its pieces count together.
    let mut things = BTreeMap::<usize, Vec<usize>>::new();
    for (k, i) in scene.items.iter().enumerate() {
        if i.built && !i.frame && !i.ground {
            things.entry(i.group).or_default().push(k);
        }
    }
    // Copies of one line repeat its mistake, some of them tell enough.
    let mut copies = HashMap::<_, usize>::new();
    things.retain(|_, t| {
        let i = &scene.items[t[0]];
        let n = copies.entry((i.line, i.place.model)).or_default();
        *n += 1;
        *n <= COPIES
    });
    let list: Vec<_> = things.into_iter().collect();
    let work = list.len() * 2000;
    let look = |(group, pieces): &(usize, Vec<usize>)| {
        // Rooms below a landscape lie in its solid ground.
        let bounds = pieces.iter().map(|k| scene.items[*k].bounds);
        let bounds = bounds.reduce(Bounds::union).expect("a piece");
        let mid = (bounds.min + bounds.max) * 0.5;
        let indoors = rooms.iter().any(|r| r.holds(mid, 0.3));
        if let Some(track) = memory.and_then(|m| m.thing(*group, indoors)) {
            return (None, Some((*group, track)));
        }
        let look = |w: &Watch<'_>| w.thing(pieces, indoors);
        let (found, track) = Watch::track(scene, indoors, look, Option::is_none);
        (found, track.map(|t| (*group, t)))
    };
    let found = theo_geom::try_parts(
        list.iter(),
        work,
        |_| 1,
        |_, t| Ok::<_, std::convert::Infallible>(look(t)),
    )
    .unwrap_or_else(|e| match e {});
    // Two things in each other are one mistake.
    let mut pairs = std::collections::HashSet::new();
    let found = found.into_iter().map(|(found, track)| {
        tracks.extend(track.filter(|_| memory.is_some()));
        found
    });
    found
        .flatten()
        .filter(|(f, pair)| {
            let [a, b] = *pair;
            f.why != "inside" || pairs.insert([a.min(b), a.max(b)])
        })
        .map(|(f, _)| f)
        .collect()
}

/// Buildings whose rooms run into each other. One entry for each pair.
pub(super) fn houses(rooms: &[Zone]) -> Vec<Finding> {
    /// Walls and small bays of neighbours may share this much.
    const SHARED: f64 = 0.5;
    let meet = |a: &Zone, b: &Zone| {
        let high = (a.at.z + a.size.z).min(b.at.z + b.size.z) - a.at.z.max(b.at.z);
        // Along the walls of both, their middles must lie far enough apart.
        let flat = [(a, b), (b, a)].into_iter().all(|(a, b)| {
            let [x, y] = a.local(b.at);
            let (s, c) = libm::sincos((b.yaw - a.yaw).to_radians());
            let [w, d] = [0.5 * b.size.x, 0.5 * b.size.y];
            let across = 0.5 * a.size.x + c.abs() * w + s.abs() * d - x.abs();
            let along = 0.5 * a.size.y + s.abs() * w + c.abs() * d - y.abs();
            across.min(along) > SHARED
        });
        high > SHARED && flat
    };
    let mut pairs = BTreeMap::new();
    for (i, b) in rooms.iter().enumerate() {
        for a in &rooms[..i] {
            if !a.group.is_empty() && !b.group.is_empty() && a.group != b.group && meet(a, b) {
                pairs.entry([&a.group, &b.group]).or_insert((a, b));
            }
        }
    }
    let tell = |([one, two], (a, b)): ([&String; 2], (&Zone, &Zone))| {
        let why = format!(
            "building {two} stands in {one}, room {} in {}: move one with at=",
            b.name, a.name
        );
        let mut f = Finding::new("inside", b.at, b.line, why);
        f.near = (a.line > 0).then_some(a.line);
        f.room.clone_from(&b.name);
        f
    };
    pairs.into_iter().map(tell).collect()
}

impl Scene<'_> {
    /// Furniture and the like from the catalog or a library, which is known
    /// to stand on the floor. Its shapes are not in the script.
    pub(super) fn finished(&self, item: &Item<'_>) -> bool {
        let from = self.input.origins.get(item.place.model);
        from.is_some_and(|o| o.parts.iter().all(|p| p.line == o.line))
    }
}
impl Watch<'_> {
    /// Next surface of something else, its distance and whether it is seen
    /// from its inner side.
    pub(super) fn other(
        &self,
        p: Vec3,
        dir: Vec3,
        group: usize,
        reach: f64,
    ) -> Option<(f64, bool, usize)> {
        let mut gone = 0.;
        for _ in 0..24 {
            let hit = self.cast_within(p + dir * gone, dir, reach - gone)?;
            gone += hit.distance;
            if gone > reach {
                return None;
            }
            let k = hit.object_id as usize - 1;
            if self.items[k].group != group {
                return Some((gone, hit.normal.dot(dir) > 0., k));
            }
            gone += 1e-5 * (1. + gone);
        }
        None
    }

    /// Whether a point lies in something solid, and in what. One side may
    /// touch a neighbour, whose surface then hides the own one.
    fn inside(&self, p: Vec3, group: usize) -> (bool, Option<usize>) {
        let look = |dir: Vec3| self.other(p, dir, group, f64::INFINITY).filter(|h| h.1);
        let mut seen = vec![];
        for (i, dir) in [Vec3::X, Vec3::Z, -Vec3::X, Vec3::Y, -Vec3::Y]
            .into_iter()
            .enumerate()
        {
            seen.extend(look(dir).map(|h| h.2));
            for &k in &seen {
                let own = self.items[k].group;
                if seen.iter().filter(|o| self.items[**o].group == own).count() > 1 {
                    return (true, Some(k));
                }
            }
            // In the open neither of the first two meets an inner side.
            if i == 1 && seen.is_empty() {
                break;
            }
        }
        (seen.len() > 1, None)
    }

    fn thing(&self, pieces: &[usize], indoors: bool) -> Option<(Finding, [usize; 2])> {
        let first = &self.items[pieces[0]];
        let bounds = pieces.iter().map(|k| self.items[*k].bounds);
        let bounds = bounds.reduce(Bounds::union)?;
        let size = bounds.max - bounds.min;
        // A model around everything is the scene itself.
        if size.max_element() > 12. {
            return None;
        }
        let whole = self.input.bounds.max - self.input.bounds.min;
        if size.x > 0.6 * whole.x && size.y > 0.6 * whole.y {
            return None;
        }
        let points = self.sample(pieces);
        if points.is_empty() {
            return None;
        }
        let mid = (bounds.min + bounds.max) * 0.5;
        let mut within = BTreeMap::<usize, (usize, Vec3)>::new();
        let mut held = false;
        for p in &points {
            let (some, a) = self.inside(*p, first.group);
            held |= some;
            if let Some(a) = a.filter(|a| !(indoors && self.items[*a].ground)) {
                let at = within.entry(self.items[a].group);
                let (n, high) = at.or_insert((0, *p));
                *n += 1;
                if p.z > high.z {
                    *high = *p;
                }
            }
        }
        let most = within.iter().max_by_key(|(g, n)| (n.0, **g));
        if let Some((&group, &(n, high))) = most {
            let other = self.items.iter().find(|i| i.group == group)?;
            let share = n as f64 / points.len() as f64;
            // Ivy in a wall is fine, and a post in the earth too.
            // Parts of a building of its own run through each other as well.
            let own = other.line == first.line && other.place.model != first.place.model;
            let limit = match (other.ground, self.finished(first) && !own) {
                (true, _) => 0.6,
                (_, true) => 0.2,
                _ => 0.97,
            };
            // A rug lies on uneven slabs and on paint.
            let lies = || {
                let flat = |p: Vec3| {
                    let up = self.top(other, p).map(|z| z - bounds.min.z);
                    up.is_some_and(|z| z.abs() < 0.01)
                };
                self.finished(first) && size.z < 0.05 && (flat(mid) || flat(high))
            };
            // Paint on a floor is a little higher than the floor.
            let stands = !other.ground && size.z > 0.1 && high.z < bounds.min.z + 0.02;
            if share >= limit && (other.built || other.ground) && !lies() && !stands {
                return Some(self.stuck(first, bounds, other, share));
            }
        }
        if let Some(other) = self.crossed(pieces, first, bounds) {
            let (model, near) = (self.name(first), self.name(other));
            let fix = format!("{model} runs through {near}, move one of them aside");
            let f = Finding {
                near: (other.line > 0 && other.line != first.line).then_some(other.line),
                model,
                ..Finding::new("inside", mid, first.line, fix)
            };
            return Some((f, [first.group, other.group]));
        }
        if held {
            return None;
        }
        self.loose(pieces, bounds, &points)
            .map(|f| (f, [first.group; 2]))
    }

    /// Corners of all parts, pulled in a little.
    fn sample(&self, pieces: &[usize]) -> Vec<Vec3> {
        let mut all = vec![];
        for &k in pieces {
            let place = self.items[k].place;
            for part in self.input.models[place.model].source.parts() {
                let b = part.solid.metrics().bounds;
                let mid = (b.min + b.max) * 0.5;
                let mesh = &part.solid.mesh().vertices;
                let every = (mesh.len() / 8).max(1);
                for p in mesh.iter().step_by(every) {
                    all.push(place.transform(mid + (*p - mid) * 0.97));
                }
            }
        }
        let every = all.len().div_ceil(POINTS).max(1);
        all.into_iter().step_by(every).collect()
    }

    /// Another finished thing whose surface many edges of this one pierce.
    /// Crates and chests are hollow, so no point lies inside of their wood.
    fn crossed(&self, pieces: &[usize], first: &Item<'_>, bounds: Bounds) -> Option<&Item<'_>> {
        if !self.finished(first) {
            return None;
        }
        self.near(bounds);
        let other = |k: usize| {
            let o = &self.items[k];
            // Legs stand in a rug.
            let [a, b] = [bounds, o.bounds].map(|b| (b.min.z, b.max.z - b.min.z));
            let rug = a.1.min(b.1) < 0.05 && a.1.max(b.1) > 0.1 && (a.0 - b.0).abs() < 0.05;
            !rug && o.group != first.group && !o.frame && !o.ground && o.built && self.finished(o)
        };
        let meets = |b: Bounds| b.min.cmplt(bounds.max).all() && bounds.min.cmplt(b.max).all();
        let mut near = square(bounds)
            .filter_map(|at| self.squares.get(&at))
            .flatten()
            .map(|k| *k as usize);
        let near = near.any(|k| meets(self.items[k].bounds) && other(k));
        if !near {
            return None;
        }
        let mut edges = vec![];
        for &k in pieces {
            let place = self.items[k].place;
            for part in self.input.models[place.model].source.parts() {
                let mesh = part.solid.mesh();
                let ends = mesh.triangles.iter().map(|t| [t[0], t[1]]);
                edges.extend(
                    ends.map(|e| e.map(|i| place.transform(mesh.vertices[i as usize])))
                        .filter(|[a, b]| a.distance(*b) > 0.05),
                );
            }
        }
        let every = edges.len().div_ceil(4 * POINTS).max(1);
        let edges: Vec<_> = edges.into_iter().step_by(every).collect();
        let mut hits = BTreeMap::<usize, usize>::new();
        // The lower edges of a thing on a table lie in the plane of its top,
        // the upper ones in the plane of what stands on it.
        let mid = 0.5 * (bounds.min.z + bounds.max.z);
        let clear = 0.012f64.min(0.25 * (bounds.max.z - bounds.min.z));
        let inward = |p: Vec3| p.with_z(p.z + if p.z < mid { clear } else { -clear });
        for edge in &edges {
            let [a, b] = edge.map(inward);
            let way = b - a;
            let long = way.length();
            let hit = self.other(a, way / long, first.group, long);
            if let Some((_, _, k)) = hit.filter(|h| other(h.2)) {
                *hits.entry(self.items[k].group).or_default() += 1;
            }
        }
        let (group, n) = hits.into_iter().max_by_key(|(g, n)| (*n, *g))?;
        if n * 10 < edges.len() {
            return None;
        }
        self.items.iter().find(|i| i.group == group)
    }

    fn stuck(
        &self,
        item: &Item<'_>,
        bounds: Bounds,
        other: &Item<'_>,
        share: f64,
    ) -> (Finding, [usize; 2]) {
        let model = self.name(item);
        let near = self.name(other);
        let percent = (share * 100.).round();
        let mid = (bounds.min + bounds.max) * 0.5;
        let top = self.top(other, mid);
        let (why, fix) = if other.ground
            || top.is_some_and(|z| {
                z - bounds.min.z < 0.9 * (bounds.max.z - bounds.min.z) && self.flat(other)
            }) {
            let up = say(top.unwrap_or(bounds.max.z) - bounds.min.z);
            let below = if other.ground { "the ground" } else { &near };
            (
                "sunken",
                format!("{percent}% of {model} lie in {below}, raise it by {up}"),
            )
        } else if item.place.model == other.place.model
            && point(item.place.at).distance(point(other.place.at)) < 0.01
        {
            ("inside", format!("{model} stands here twice, remove one"))
        } else {
            (
                "inside",
                format!("{percent}% of {model} lie inside {near}, move it out"),
            )
        };
        let f = Finding {
            near: (other.line > 0 && other.line != item.line).then_some(other.line),
            model,
            size: vec![share],
            ..Finding::new(why, mid, item.line, fix)
        };
        (f, [item.group, other.group])
    }
    fn flat(&self, item: &Item<'_>) -> bool {
        let s = item.bounds.max - item.bounds.min;
        s.z < 0.3 * s.x.min(s.y)
    }
    /// Upper side of one model above or below a position.
    fn top(&self, other: &Item<'_>, p: Vec3) -> Option<f64> {
        let mut q = p.with_z(other.bounds.max.z + 1.);
        for _ in 0..32 {
            let hit = self.cast(q, -Vec3::Z)?;
            q.z -= hit.distance;
            if self.item(hit.object_id).group == other.group {
                return Some(q.z);
            }
            q.z -= 1e-4;
        }
        None
    }

    /// Nothing touches this thing. Report a slip, not a cloud or a bird.
    fn loose(&self, pieces: &[usize], bounds: Bounds, points: &[Vec3]) -> Option<Finding> {
        let item = &self.items[pieces[0]];
        // A wall behind the thing may be turned with it.
        let (s, c) = libm::sincos(f64::from(item.place.yaw).to_radians());
        let (x, y) = (Vec3::new(c, s, 0.), Vec3::new(-s, c, 0.));
        let dirs = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, x, -x, y, -y];
        let height = bounds.max.z - bounds.min.z;
        // From the lower side of the thing straight down.
        let low = bounds.min.z + 0.02 + 0.05 * height;
        let mut gap = f64::INFINITY;
        let mut onto = None;
        let mut feet = self.feet(pieces, low);
        // Its corners may stick out over a smaller thing below.
        if let Some(sum) = feet.iter().copied().reduce(|a, b| a + b) {
            feet.push((sum / feet.len() as f64).with_z(bounds.min.z));
        }
        for p in &feet {
            // Both lie in one plane, a ray could miss that.
            let below = *p - Vec3::Z * 0.01;
            if (self.other(below, -Vec3::Z, item.group, 1e4)).is_some_and(|h| h.1)
                || self.inside(below, item.group).0
            {
                return None;
            }
            if let Some((d, _, k)) = self.other(*p + Vec3::Z * 0.01, -Vec3::Z, item.group, 1e4) {
                let d = d - 0.01 - (p.z - bounds.min.z);
                if d < gap {
                    (gap, onto) = (d, Some(k));
                }
            }
        }
        let onto = onto?;
        // Shingles and leaves of a pile overlap, a slip is larger.
        let most = if self.finished(item) {
            0.4 + 0.5 * height
        } else {
            0.15 + 0.25 * height
        };
        if gap < TOUCH + 0.01 * height || gap > most {
            return None;
        }
        // It hangs from the ceiling, or on a wall.
        let reach = TOUCH + 0.02 * height;
        let mut all: Vec<_> = points.to_vec();
        all.extend(feet);
        // A board with pans hangs before the uneven face of a wall.
        let side = if self.finished(item) { 0.08 } else { reach };
        let touches = |p: &Vec3| {
            dirs.iter().any(|d| {
                let reach = if d.z == 0. { side.max(reach) } else { reach };
                self.other(*p, *d, item.group, reach).is_some()
            })
        };
        if all.iter().any(touches) || self.rests(pieces, low) {
            return None;
        }
        let model = self.name(item);
        let below = if self.items[onto].ground {
            "the ground".to_owned()
        } else {
            self.name(&self.items[onto])
        };
        let fix = format!("{model} hangs {} above {below}, lower it by that", say(gap));
        let mid = (bounds.min + bounds.max) * 0.5;
        Some(Finding {
            model,
            size: vec![gap],
            ..Finding::new("floating", mid.with_z(bounds.min.z), item.line, fix)
        })
    }
    /// Whether a foot stands on a surface in its own plane. A ray meets only
    /// one of the two there.
    fn rests(&self, pieces: &[usize], low: f64) -> bool {
        let group = self.items[pieces[0]].group;
        let feet = self.feet(pieces, low);
        for p in &feet {
            let more = Vec3::splat(TOUCH);
            self.near(Bounds {
                min: *p - more,
                max: *p + more,
            });
        }
        let near = |b: &Bounds, p: &Vec3| {
            let more = Vec3::splat(TOUCH);
            p.cmpge(b.min - more).all() && p.cmple(b.max + more).all()
        };
        let others = self.items.iter().filter(|o| o.group != group);
        others.into_iter().any(|o| {
            let feet: Vec<_> = feet.iter().filter(|p| near(&o.bounds, p)).collect();
            !feet.is_empty()
                && self.input.models[o.place.model]
                    .source
                    .parts()
                    .iter()
                    .any(|part| {
                        let mesh = part.solid.mesh();
                        mesh.triangles.iter().any(|t| {
                            let t = t.map(|i| o.place.transform(mesh.vertices[i as usize]));
                            feet.iter().any(|p| above(&t, **p))
                        })
                    })
        })
    }
    /// Lowest corners of a thing.
    fn feet(&self, pieces: &[usize], low: f64) -> Vec<Vec3> {
        let mut all = vec![];
        for i in pieces.iter().map(|k| &self.items[*k]) {
            for part in self.input.models[i.place.model].source.parts() {
                let corners = part.solid.mesh().vertices.iter();
                all.extend(
                    corners
                        .map(|p| i.place.transform(*p))
                        .filter(|p| p.z <= low),
                );
            }
        }
        let every = all.len().div_ceil(POINTS).max(1);
        all.into_iter().step_by(every).collect()
    }
}
impl Scene<'_> {
    /// The same for a check that is never remembered.
    pub(super) fn other(
        &self,
        p: Vec3,
        dir: Vec3,
        group: usize,
        reach: f64,
    ) -> Option<(f64, bool, usize)> {
        Watch::new(self).other(p, dir, group, reach)
    }
}
