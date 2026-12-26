//! Ways of patrols: around a camp or building, along a path, through the
//! rooms of a house or on a round over free ground. Each one follows places
//! that a person reaches, is pulled straight and keeps off corners.
use super::super::super::marks::{Order, Route, Wish};
use super::super::body::PERSON;
use super::*;

/// Metres of one patrol, there or around.
const LONG: f64 = 90.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Around {
    Camp,
    Rooms,
    Path,
    Building,
    Ground,
}
impl Around {
    fn name(self) -> &'static str {
        ["camp", "rooms", "path", "building", "ground"][self as usize]
    }
}

/// A round that turns once, not a tangle of corners.
fn simple(points: &[Vec3]) -> bool {
    let n = points.len();
    let turns = (0..n).map(|i| {
        let [a, p, b] = [i + n - 1, i, i + 1].map(|k| points[k % n]);
        let (one, two) = ((p - a).with_z(0.), (b - p).with_z(0.));
        let turn = one.normalize_or_zero().dot(two.normalize_or_zero());
        libm::acos(turn.clamp(-1., 1.))
    });
    let turns: Vec<_> = turns.collect();
    turns.iter().sum::<f64>() < 1.45 * TAU && turns.iter().all(|t| *t < 2.3)
}

/// A place for each metre of a way.
fn paces(points: &[Vec3], closed: bool) -> Vec<Vec3> {
    let next = points.iter().skip(1).chain(closed.then(|| &points[0]));
    let legs = points.iter().zip(next);
    let legs = legs.flat_map(|(a, b)| {
        let n = a.distance(*b).ceil().max(1.) as usize;
        (0..n).map(move |i| *a + (*b - *a) * (i as f64 / n as f64))
    });
    legs.collect()
}

struct Draft {
    around: &'static str,
    closed: bool,
    points: Vec<Vec3>,
    /// Points that somebody comes by on purpose.
    stops: Vec<usize>,
}

/// Who walks: a mark, or only a place to begin.
struct Walker<'a> {
    mark: Option<usize>,
    spot: &'a Spot,
    camp: Option<Vec3>,
    seed: u32,
}

impl World<'_> {
    /// What a patrol of this place could follow, the most fitting one first.
    fn choices(&self, w: &Walker<'_>) -> Vec<Around> {
        let mut list = vec![];
        if w.camp.is_some() {
            return vec![Around::Camp, Around::Ground];
        }
        match w.spot.room {
            Some(r) if !self.zones[r].group.is_empty() => list.push(Around::Rooms),
            Some(_) => {}
            None => {
                if w.spot.path < 18. {
                    list.push(Around::Path);
                }
                if w.spot.house < 25. {
                    list.push(Around::Building);
                }
            }
        }
        list.push(Around::Ground);
        list
    }

    fn drafts(&self, w: &Walker<'_>, around: Around) -> Vec<Draft> {
        let all = match around {
            Around::Rooms => self.through(w),
            _ => self.draft(w, around).into_iter().collect(),
        };
        let all = all.into_iter().filter_map(|d| {
            let around = around.name();
            self.finish(Draft { around, ..d })
        });
        // The player must not begin in the middle of it.
        let near = 0.5 * (0.14 * self.longest).clamp(6., 40.);
        let clear = |p: &Vec3| {
            let part = self.parts.get(self.net.rooms.at(*p, 0.));
            flat(*p, self.start) > near.min(10.) && !part.is_some_and(|p| p.large && p.first)
        };
        all.filter(|d| d.points.iter().all(clear)).collect()
    }
    fn draft(&self, w: &Walker<'_>, around: Around) -> Option<Draft> {
        match around {
            Around::Camp => {
                let camp = w.camp?;
                let wide = 6. + 3. * chance(w.seed, 21, 0);
                (0..3).find_map(|i| self.ring(w, camp, wide * (1. - 0.2 * f64::from(i))))
            }
            Around::Ground => {
                let mid = w.spot.at;
                let limit = w.spot.room.map_or(99., |r| {
                    let size = self.zones[r].size;
                    0.36 * size.x.min(size.y)
                });
                let wide = (6. + 8. * chance(w.seed, 22, 0)).min(limit);
                let rings =
                    (0..4).find_map(|i| self.ring(w, mid, wide * (1. - 0.2 * f64::from(i))));
                rings.or_else(|| self.shuttle(w))
            }
            Around::Building => self.outside(w),
            Around::Path => self.along(w),
            Around::Rooms => None,
        }
    }

    fn large(&self, s: &Spot) -> bool {
        self.parts.get(s.room).is_some_and(|p| p.large)
    }

    /// A free place of the net close to a position.
    fn stop(&self, p: Vec3, reach: f64) -> Option<Place> {
        let place = self.net.next(p, reach)?;
        let at = self.net.at(place);
        let good = self.net.field.free(at, 0.4)
            && self.net.field.slope(at, 0.4) < 0.6
            && !self.net.field.perched(at);
        good.then_some(place)
    }

    /// Stops joined by ways, first to last or all around.
    fn join(&self, stops: &[Place], closed: bool) -> Option<Draft> {
        let mut points = vec![self.net.at(*stops.first()?)];
        let mut at = vec![0];
        let next = stops.iter().skip(1).chain(closed.then(|| &stops[0]));
        for (a, b) in stops.iter().zip(next) {
            // A detour through half of the world is no round any more. Pulled
            // tight a line gets shorter, by much less than half.
            let most = 14. + 2.5 * self.net.at(*a).distance(self.net.at(*b));
            let leg = self.net.line(*a, *b, 2. * most)?;
            let long: f64 = leg.windows(2).map(|p| p[0].distance(p[1])).sum();
            if long > most {
                return None;
            }
            points.extend(&leg[1..]);
            at.push(points.len() - 1);
        }
        if closed {
            points.pop();
            at.pop();
        }
        (points.len() > 1).then_some(Draft {
            around: "",
            closed,
            points,
            stops: at,
        })
    }

    fn ring(&self, w: &Walker<'_>, mid: Vec3, wide: f64) -> Option<Draft> {
        if wide < 1.6 {
            return None;
        }
        let n = if wide > 4.5 { 8 } else { 6 };
        let turn = chance(w.seed, 23, 1) * TAU;
        let mut stops: Vec<Place> = vec![];
        for i in 0..n {
            let (s, c) = libm::sincos(turn + f64::from(i) * TAU / f64::from(n));
            let r = wide * (0.8 + 0.4 * chance(w.seed, 24, i as u32));
            let p = mid + Vec3::new(c * r, s * r, 0.);
            let z = self.net.field.open(p.x, p.y).map_or(mid.z, |q| q.z);
            // On a slope the ground out there is higher or lower.
            let z = if w.spot.room.is_none() { z } else { mid.z };
            let Some(place) = self.stop(p.with_z(z), 0.35 * wide + 1.) else {
                continue;
            };
            let same = |q: &Place| self.net.at(*q).distance(self.net.at(place)) < 0.25 * wide;
            if !stops.iter().any(same) && stops.first().is_none_or(|q| q.0 == place.0) {
                stops.push(place);
            }
        }
        if stops.len() * 3 < n as usize * 2 {
            return None;
        }
        // Nobody walks out to a corner only to turn around in it.
        let mut i = 0;
        while i < stops.len() && stops.len() > 3 {
            let k = stops.len();
            let [a, b, c] = [i + k - 1, i, i + 1].map(|j| self.net.at(stops[j % k]));
            if flat(a, b) + flat(b, c) > 1.7 * flat(a, c) {
                stops.remove(i);
                i = i.saturating_sub(1);
            } else {
                i += 1;
            }
        }
        self.join(&stops, true).filter(|d| simple(&d.points))
    }

    /// There and back between two waiting points, for a room full of things.
    fn shuttle(&self, w: &Walker<'_>) -> Option<Draft> {
        let start = w.spot.place?;
        let from = self.net.at(start);
        let turn = chance(w.seed, 27, 0) * TAU;
        let far = |wide: f64| {
            (0..12).filter_map(move |i| {
                let (s, c) = libm::sincos(turn + f64::from(i) * TAU / 12.);
                self.stop(from + Vec3::new(c * wide, s * wide, 0.), 1.)
            })
        };
        [9., 6., 4., 2.5].into_iter().find_map(|wide| {
            far(wide).filter(|p| p.0 == start.0).find_map(|p| {
                let d = self.join(&[start, p], false)?;
                let long: f64 = d.points.windows(2).map(|p| p[0].distance(p[1])).sum();
                (long < 1.35 * from.distance(self.net.at(p)) + 0.5).then_some(d)
            })
        })
    }

    /// Around the walls of the next building.
    fn outside(&self, w: &Walker<'_>) -> Option<Draft> {
        let p = w.spot.at;
        let far = |z: &Zone| {
            let [x, y] = z.local(p);
            let out = |v: f64, w: f64| (v.abs() - 0.5 * w).max(0.);
            out(x, z.size.x).hypot(out(y, z.size.y))
        };
        let houses = self.zones.iter().filter(|z| !z.group.is_empty());
        let near = houses.min_by(|a, b| far(a).total_cmp(&far(b)))?;
        // A box along the walls of its rooms.
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for z in self.zones.iter().filter(|z| z.group == near.group) {
            for [x, y] in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
                let c = near.local(z.point(x * z.size.x, y * z.size.y, 0.));
                for k in 0..2 {
                    (lo[k], hi[k]) = (lo[k].min(c[k]), hi[k].max(c[k]));
                }
            }
        }
        for gap in [2.6, 3.6, 5.] {
            let [a, b] = lo.map(|v| v - gap);
            let [c, d] = hi.map(|v| v + gap);
            if 2. * (c - a + d - b) > 2.5 * LONG {
                return None;
            }
            // The corners are cut a little.
            let cut = 0.8;
            let corners = [
                [a + cut, b],
                [c - cut, b],
                [c, b + cut],
                [c, d - cut],
                [c - cut, d],
                [a + cut, d],
                [a, d - cut],
                [a, b + cut],
            ];
            let stops: Option<Vec<_>> = (corners.iter())
                .map(|[x, y]| {
                    let q = near.point(*x, *y, 0.);
                    let q = self.net.field.open(q.x, q.y).unwrap_or(q);
                    self.stop(q, 2.2)
                })
                .collect();
            let Some(mut stops) = stops else { continue };
            stops.dedup();
            if stops.len() > 3 && stops.iter().all(|s| s.0 == stops[0].0) {
                if let Some(d) = self.join(&stops, true) {
                    return Some(d);
                }
            }
        }
        None
    }

    /// Up and down a stretch of the next path.
    fn along(&self, w: &Walker<'_>) -> Option<Draft> {
        let ways = &self.net.field.scene.input.facts.ways;
        let p = w.spot.at;
        let near = ways.iter().map(|w| (beside(p, &w.points), w));
        let ((_, mid), way) = near.min_by(|a, b| a.0.0.total_cmp(&b.0.0))?;
        let half = 14. + 16. * chance(w.seed, 25, 0);
        let mut run = 0.;
        let mut marks = vec![];
        // Every few metres along the middle, a little aside.
        let aside = (0.5 * way.width - 0.5).clamp(0., 0.8) * (chance(w.seed, 26, 0) - 0.5) * 2.;
        let mut next = (mid - half).max(1.);
        for pair in way.points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let d = [b[0] - a[0], b[1] - a[1]];
            let long = d[0].hypot(d[1]).max(1e-9);
            while next <= run + long && next <= mid + half {
                let t = (next - run) / long;
                let x = a[0] + d[0] * t - d[1] / long * aside;
                let y = a[1] + d[1] * t + d[0] / long * aside;
                marks.push((next, [x, y]));
                next += 5.;
            }
            run += long;
        }
        // The longest free part around the middle.
        let mut best: Vec<(f64, Vec3)> = vec![];
        let mut part: Vec<(f64, Vec3)> = vec![];
        for (s, [x, y]) in marks {
            let at = self
                .net
                .field
                .open(x, y)
                .filter(|q| self.net.field.free(*q, 0.4) && flat(*q, self.start) > 12.);
            let joined = |a: Vec3, b: Vec3| self.net.field.passes(a, b);
            match (at, part.last()) {
                (Some(q), Some(l)) if joined(l.1, q) => part.push((s, q)),
                (Some(q), _) => part = vec![(s, q)],
                (None, _) => part.clear(),
            }
            if part.len() > best.len() {
                best = part.clone();
            }
        }
        if best.len() < 4 || self.net.reaches(best[0].1, 2.).is_none() {
            return None;
        }
        let points: Vec<_> = best.iter().map(|b| b.1).collect();
        let last = points.len() - 1;
        Some(Draft {
            around: "",
            closed: false,
            stops: vec![0, last / 2, last],
            points,
        })
    }

    /// Through the rooms next to the own one and back, some ways to choose
    /// from.
    fn through(&self, w: &Walker<'_>) -> Vec<Draft> {
        let Some((first, start)) = w.spot.room.zip(w.spot.place) else {
            return vec![];
        };
        let group = &self.zones[first].group;
        let hall = |r: usize| self.parts.get(Some(r)).is_some_and(|p| p.hall);
        let middle = |r: usize| {
            let z = &self.zones[r];
            // Tables stand in the middle, so look around it.
            (0..30).find_map(|i| {
                let (s, c) = libm::sincos(f64::from(i) * 2.4 + f64::from(w.seed % 7));
                let r = 0.35 * f64::from(i).sqrt();
                let p = z.point(c * r, s * r, 0.);
                let place = self.net.next(p, 0.5).filter(|q| q.0 == start.0)?;
                self.net
                    .field
                    .free(self.net.at(place), 0.4)
                    .then_some(place)
            })
        };
        let mut open: Vec<Place> = (0..self.zones.len())
            .filter(|r| *r != first && self.zones[*r].group == *group && !hall(*r))
            .filter_map(middle)
            .collect();
        // One end lies in the own room, the other in one that is a good walk
        // away. The way there leads through those between.
        let least = if self.large(w.spot) { 20. } else { 12. };
        let long = least + 26. * chance(w.seed, 28, 0);
        let off = |d: f64| (d - long).abs();
        let far = |p: &Place| self.net.at(*p).distance(self.net.at(start));
        open.sort_by(|a, b| off(far(a)).total_cmp(&off(far(b))));
        let ways = open.iter().take(8).filter_map(|p| {
            let d = self.join(&[start, *p], false)?;
            let long: f64 = d.points.windows(2).map(|p| p[0].distance(p[1])).sum();
            (long < 0.7 * LONG).then_some((off(long), d))
        });
        let mut ways: Vec<_> = ways.collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        ways.into_iter().take(4).map(|w| w.1).collect()
    }

    /// Corners farther from walls, and the real height of the ground between.
    fn finish(&self, mut d: Draft) -> Option<Draft> {
        let field = self.net.field;
        // Points close together make a walker tremble.
        let mut i = 0;
        while i < d.points.len() && d.points.len() > 3 {
            let n = d.points.len();
            let ends = !d.closed && (i == 0 || i == n - 1);
            let (a, p, b) = (
                d.points[(i + n - 1) % n],
                d.points[i],
                d.points[(i + 1) % n],
            );
            let stop = d.stops.contains(&i) && d.around == "own";
            let close = a.distance(p).min(p.distance(b)) < 1.;
            let plain = {
                let (one, two) = ((p - a).normalize_or_zero(), (b - p).normalize_or_zero());
                one.dot(two) > 0.998
            };
            if ends || stop || !(close || plain) || !field.passes(a, b) {
                i += 1;
                continue;
            }
            d.points.remove(i);
            // Whoever wanted to stop here does so at the next point.
            let left = n - 1;
            for s in &mut d.stops {
                if *s > i || *s == left {
                    *s = s.saturating_sub(1);
                }
            }
            d.stops.dedup();
        }
        let n = d.points.len();
        for i in 0..n {
            if !d.closed && (i == 0 || i == n - 1) {
                continue;
            }
            let (a, p, b) = (
                d.points[(i + n - 1) % n],
                d.points[i],
                d.points[(i + 1) % n],
            );
            let one = (p - a).with_z(0.).normalize_or_zero();
            let two = (b - p).with_z(0.).normalize_or_zero();
            let out = (one - two).normalize_or_zero();
            if one.dot(two) > 0.985 {
                continue;
            }
            for far in [0.7, 0.45, 0.2] {
                let q = p + out * far;
                let Some(q) = field.walk(p, q) else { continue };
                if field.free(q, 0.36) && field.passes(a, q) && field.passes(q, b) {
                    d.points[i] = q;
                    break;
                }
            }
        }
        // Points where the ground leaves the straight line.
        let mut points = vec![];
        let mut stops = vec![];
        let ends = if d.closed { n } else { n - 1 };
        for i in 0..n {
            if d.stops.contains(&i) {
                stops.push(points.len());
            }
            points.push(d.points[i]);
            if i < ends {
                self.bow(d.points[i], d.points[(i + 1) % n], 0, &mut points)?;
            }
        }
        (d.points, d.stops) = (points, stops);
        let pairs = d.points.windows(2).map(|p| p[0].distance(p[1]));
        let long: f64 = pairs.sum();
        (long > 5. && d.points.len() < 400).then_some(d)
    }
    fn bow(&self, a: Vec3, b: Vec3, depth: usize, points: &mut Vec<Vec3>) -> Option<()> {
        let field = self.net.field;
        let long = flat(a, b);
        if long < 1. || depth > 7 {
            return Some(());
        }
        let ground = |t: f64| {
            let p = a + (b - a) * t;
            let z = field
                .hall
                .ground(p + Vec3::Z * (0.3 + 0.35 * long.min(4.)), 4., false)?;
            Some((p.with_z(z), (z - p.z).abs()))
        };
        let steps = [0.25, 0.5, 0.75].map(ground);
        let [one, mid, two] = steps;
        let (one, mid, two) = (one?, mid?, two?);
        if one.1.max(mid.1).max(two.1) > 0.05 {
            self.bow(a, mid.0, depth + 1, points)?;
            points.push(mid.0);
            self.bow(mid.0, b, depth + 1, points)?;
        }
        Some(())
    }

    /// Tangents that round the corners without touching anything.
    fn bends(&self, points: &[Vec3], closed: bool) -> Vec<Vec3> {
        let field = self.net.field;
        let n = points.len();
        let mut all = vec![Vec3::ZERO; n];
        for i in 0..n {
            if !closed && (i == 0 || i == n - 1) {
                continue;
            }
            let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let dir = ((b - p).normalize_or_zero() + (p - a).normalize_or_zero()) * 0.5;
            // Whoever turns back stands still first.
            if dir.length() < 0.35 {
                continue;
            }
            let long = (0.3 * a.distance(p).min(p.distance(b))).min(1.2);
            all[i] = dir.normalize_or_zero() * long;
        }
        let curve = |all: &[Vec3], i: usize, t: f64| {
            let j = (i + 1) % n;
            let [p, q] = [points[i], points[j]];
            let [c, d] = [p + all[i], q - all[j]];
            let u = 1. - t;
            p * (u * u * u) + c * (3. * u * u * t) + d * (3. * u * t * t) + q * (t * t * t)
        };
        for _ in 0..4 {
            let mut bad = HashSet::new();
            for i in 0..if closed { n } else { n - 1 } {
                let j = (i + 1) % n;
                let m = (points[i].distance(points[j]) / 0.25).ceil().max(2.) as usize;
                let good = (0..=m).all(|k| {
                    let p = curve(&all, i, k as f64 / m as f64);
                    let z = field.hall.ground(p + Vec3::Z * 0.5, 1., false);
                    z.is_some_and(|z| {
                        (z - p.z).abs() < 0.12 && field.hall.fits(p.with_z(z), PERSON)
                    })
                });
                if !good {
                    bad.extend([i, j]);
                }
            }
            if bad.is_empty() {
                return all;
            }
            for i in bad {
                let half = all[i] * 0.4;
                all[i] = if half.length() < 0.06 {
                    Vec3::ZERO
                } else {
                    half
                };
            }
        }
        // Straight pieces are known to be free.
        vec![Vec3::ZERO; n]
    }

    fn route(&self, d: Draft, name: String, enemy: Option<String>, seed: u32) -> Route {
        let n = d.stops.len();
        let waits = d.stops.iter().enumerate().filter(|(k, _)| {
            // Always at both ends, now and then in between.
            !d.closed && (*k == 0 || k + 1 == n) || chance(seed, 31, *k as u32) < 0.34
        });
        let time = |k: usize| (2. + 4. * chance(seed, 32, k as u32)).round();
        let mut waits: Vec<_> = waits.map(|(k, i)| (*i, time(k))).collect();
        if waits.is_empty() {
            waits.push((d.stops.first().copied().unwrap_or(0), time(0)));
        }
        let far = d
            .stops
            .iter()
            .filter_map(|i| self.net.next(d.points[*i], 3.));
        let far = far.map(|p| self.net.dist(p)).fold(0., f64::max);
        Route {
            name,
            around: d.around,
            bends: self.bends(&d.points, d.closed),
            closed: d.closed,
            points: d.points,
            waits,
            enemy,
            difficulty: self.difficulty(far),
        }
    }
}

impl Search<'_> {
    /// Let some of the enemies walk. Returns how many routes came about.
    pub(super) fn patrols(
        &mut self,
        w: &Wish,
        region: &Region,
        anchors: &[Option<usize>],
        ghosts: &[Spot],
        first: usize,
    ) -> usize {
        if w.routes == 0 {
            return 0;
        }
        let world = self.world;
        let mut camps = HashSet::new();
        let mut walkers = vec![];
        let enemies = self.spots.clone();
        for (i, mark) in anchors.iter().enumerate() {
            let mark = mark.filter(|m| self.marks.list[*m].route.is_none());
            let spot = match (mark, ghosts.get(i)) {
                (Some(m), _) => &enemies[m],
                (None, Some(g)) => g,
                _ => continue,
            };
            let name = mark.and_then(|m| self.marks.list[m].camp.clone());
            // One of each camp goes around it, the others stay at the fire.
            if name.as_ref().is_some_and(|n| !camps.insert(n.clone())) {
                continue;
            }
            let camp = name.and_then(|n| self.marks.list.iter().find(|m| m.name == n));
            walkers.push(Walker {
                mark,
                spot,
                camp: camp.map(|c| c.at),
                seed: w.seed ^ (i as u32 + 1).wrapping_mul(0x9e37_79b9),
            });
        }
        let made = theo_geom::try_parts(
            walkers.iter(),
            walkers.len() * 2000,
            |_| 1,
            |_, w| {
                let all = world.choices(w).into_iter();
                let all = all.map(|a| (a, world.drafts(w, a)));
                // A second kind leaves a choice.
                let calm = region.whole() && !world.peaceful(w.spot.at, w.spot.room);
                let inside = |d: &Draft| {
                    d.points.iter().all(|p| {
                        if calm && world.peaceful(*p, world.net.rooms.at(*p, 0.)) {
                            return false;
                        }
                        let [x, y] = [p.x, p.y];
                        region.area.is_none_or(|[a, b, c, d]| {
                            x > a - 2. && y > b - 2. && x < c + 2. && y < d + 2.
                        })
                    })
                };
                let all = all.filter_map(|(a, mut d)| {
                    d.retain(inside);
                    (!d.is_empty()).then_some((a, d))
                });
                let all = all.take(2).enumerate().flat_map(|(k, (a, d))| {
                    let each = d.into_iter().enumerate();
                    each.map(move |(i, d)| (k as f64 + 0.2 * i as f64, a, d))
                });
                Ok::<_, std::convert::Infallible>(all.collect::<Vec<_>>())
            },
        );
        let made = made.unwrap_or_else(|e| match e {});
        let mut open: Vec<_> = walkers
            .iter()
            .zip(made)
            .filter(|(_, d)| !d.is_empty())
            .collect();
        let mut used = [0usize; 5];
        // Every metre of the routes so far.
        let mut trodden: Vec<Vec3> = vec![];
        for r in &self.marks.routes {
            trodden.extend(paces(&r.points, r.closed));
        }
        while self.marks.routes.len() < first + w.routes && !open.is_empty() {
            // As many different kinds as there are, and each in another part.
            let mut best = (f64::INFINITY, 0, 0);
            for (i, (walker, drafts)) in open.iter().enumerate() {
                let large = world.large(walker.spot);
                for (k, (rank, around, d)) in drafts.iter().enumerate() {
                    let steps = paces(&d.points, d.closed);
                    let same = |p: &&Vec3| trodden.iter().any(|q| q.distance(**p) < 2.5);
                    let twice = steps.iter().filter(same).count() as f64;
                    let share = twice / steps.len().max(1) as f64;
                    // Many rooms are walked through, again and again.
                    let kind = match around {
                        Around::Rooms if large => 0.,
                        _ if large => 3.,
                        _ => 2. * used[*around as usize] as f64,
                    };
                    let cost = kind + rank + 5. * share;
                    if cost < best.0 {
                        best = (cost, i, k);
                    }
                }
            }
            let (walker, mut drafts) = open.remove(best.1);
            let (_, around, draft) = drafts.swap_remove(best.2);
            used[around as usize] += 1;
            trodden.extend(paces(&draft.points, draft.closed));
            let enemy = walker.mark.map(|m| self.marks.list[m].name.clone());
            let name = self.route_name();
            if let Some(m) = walker.mark {
                self.marks.list[m].route = Some(name.clone());
            }
            let route = world.route(draft, name, enemy, walker.seed);
            self.marks.routes.push(route);
        }
        self.marks.routes.len() - first
    }
    fn route_name(&self) -> String {
        let order = &self.world.net.field.scene.input.facts.marks;
        let taken = |n: &str| {
            self.marks.routes.iter().any(|r| r.name == n)
                || order.beats.iter().any(|b| b.name == n)
                || order.singles.iter().any(|s| s.name == n)
        };
        let names = (1..).map(|i| format!("Route{i}"));
        names.into_iter().find(|n| !taken(n)).unwrap_or_default()
    }

    /// The routes that the author drew.
    pub(super) fn beats(&mut self, order: &Order) {
        let world = self.world;
        let field = world.net.field;
        for b in &order.beats {
            let zone = match &b.within {
                None => None,
                Some(name) => {
                    let found = super::region(name, world.zones, &world.sites);
                    let zone = found.and_then(|r| match (r.site, r.rooms) {
                        (Some(i), _) => Some(&world.sites[i].zone),
                        (_, Some(all)) => Some(&world.zones[all[0]]),
                        _ => None,
                    });
                    if zone.is_none() {
                        let fix = format!("no room, building, space or site is called {name}");
                        self.told.push(finding(b.line, Vec3::ZERO, fix));
                        continue;
                    }
                    zone
                }
            };
            let place = |[x, y]: [f64; 2]| -> std::result::Result<Place, Box<Finding>> {
                let at = zone.map_or(Vec3::new(x, y, 0.), |z| z.point(x, y, 0.));
                let inside = || {
                    let near = world.zones.iter().filter(|z| within(z, at));
                    near.map(|z| z.at.z).reduce(f64::min).unwrap_or(0.)
                };
                let z = match zone.filter(|z| z.size.z > 0.) {
                    Some(z) => z.at.z,
                    None => field.open(at.x, at.y).map_or_else(inside, |p| p.z),
                };
                let at = at.with_z(z);
                let next = world.net.reaches(at, 1.5);
                next.ok_or_else(|| {
                    let fix = format!(
                        "nobody gets from the start to this point of {}, move it to free ground",
                        b.name
                    );
                    Box::new(finding(b.line, at, fix))
                })
            };
            let stops: std::result::Result<Vec<_>, _> =
                b.points.iter().map(|p| place(*p)).collect();
            let mut stops = match stops {
                Ok(s) => s,
                Err(f) => {
                    self.told.push(*f);
                    continue;
                }
            };
            stops.dedup();
            let points = self.own(&stops, b.closed);
            let draft = points.and_then(|d| world.finish(d));
            let Some(draft) = draft else {
                let at = stops.first().map_or(Vec3::ZERO, |p| world.net.at(*p));
                let fix = format!(
                    "no free way joins the points of {}, add points around what stands between",
                    b.name
                );
                self.told.push(finding(b.line, at, fix));
                continue;
            };
            let draft = Draft {
                around: "own",
                ..draft
            };
            let route = world.route(draft, b.name.clone(), None, b.line as u32);
            self.marks.routes.push(route);
        }
    }
    /// Points in a house and before it lie in different parts of the net.
    fn own(&self, stops: &[Place], closed: bool) -> Option<Draft> {
        let net = &self.world.net;
        let mut d = Draft {
            around: "own",
            closed,
            points: vec![net.at(*stops.first()?)],
            stops: vec![0],
        };
        let next = stops.iter().skip(1).chain(closed.then(|| &stops[0]));
        for (a, b) in stops.iter().zip(next) {
            let (p, q) = (net.at(*a), net.at(*b));
            let leg = if net.field.passes(p, q) {
                vec![p, q]
            } else {
                net.line(*a, *b, f64::INFINITY)
                    .or_else(|| net.across(*a, *b))?
            };
            d.points.extend(&leg[1..]);
            d.stops.push(d.points.len() - 1);
        }
        if closed {
            d.points.pop();
            d.stops.pop();
        }
        Some(d)
    }
}
