//! Streets that follow the ground, and the plots along them.
use super::homes::{Design, Use, design};
use super::map::*;
use super::wall::{Wall, inside};
use super::*;
use std::f64::consts::{FRAC_PI_2, PI};

/// Steeper streets are no joy with a cart.
const GRADE: f64 = 0.15;
const STEP: f64 = 6.;

pub(super) struct Street {
    /// As written in the script.
    pub points: Vec<Flat>,
    /// The smooth course the ground gives it.
    pub line: Vec<Flat>,
    pub width: f64,
    pub main: bool,
    /// A way the script has already drawn.
    pub given: bool,
    /// A road out of the place, without houses and lamps.
    pub country: bool,
    /// Length along the line, up to the last plot in use.
    pub used: f64,
}
#[derive(Clone)]
pub(super) struct Market {
    pub block: Block,
    /// Unit vector from the main street into the market.
    pub out: Flat,
}
pub(super) struct House {
    pub usage: Use,
    /// Houses with the same number share their models.
    pub look: usize,
    pub design: Design,
    /// Middle of the first room and the turn of the house.
    pub at: Flat,
    pub yaw: f64,
    /// Floor, where it differs from the mean of the ground.
    pub floor: Option<f64>,
    /// All rooms, with walls and eaves.
    pub rooms: Vec<Block>,
    /// Middle of the front and the point of the street before it.
    pub door: Flat,
    pub street: Flat,
    /// Ground behind the house.
    pub yard: Option<Block>,
    /// The graves beside a church.
    pub graves: Option<Block>,
    /// How far rooms, graves and the way to the door are from `at`.
    reach: f64,
}
impl House {
    pub fn out(&self) -> Flat {
        heading(self.yaw.to_radians() - FRAC_PI_2)
    }
    /// The way from the door to the street with some room beside it.
    pub fn porch(&self) -> Block {
        let out = self.out();
        let long = far(self.door, self.street).max(1.5);
        Block::new(self.door, left(out), [-1.5, 1.5, -long, 0.4])
    }
}
pub(super) struct Plan {
    pub streets: Vec<Street>,
    pub market: Option<Market>,
    pub houses: Vec<House>,
    pub middle: Flat,
    /// Ground for crops around the farms.
    pub fields: Vec<Block>,
    /// Rows of fruit trees within the wall.
    pub orchards: Vec<Block>,
    pub wall: Option<Wall>,
}
impl Plan {
    /// Corners of a line around all houses and yards, to the left.
    pub fn ring(&self, space: f64) -> Vec<Flat> {
        let mut all: Vec<Flat> = vec![];
        for h in &self.houses {
            let blocks = h.rooms.iter().chain(&h.yard).chain(&h.graves);
            all.extend(blocks.flat_map(|b| b.wider(space).corners()));
        }
        if let Some(m) = &self.market {
            all.extend(m.block.wider(space).corners());
        }
        all.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let turn = |a: Flat, b: Flat, c: Flat| dot(left(sub(b, a)), sub(c, a));
        let mut hull: Vec<Flat> = vec![];
        for pass in 0..2 {
            let base = hull.len();
            let next: Vec<Flat> = if pass == 0 {
                all.clone()
            } else {
                all.iter().rev().copied().collect()
            };
            for p in next {
                while hull.len() >= base + 2
                    && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.
                {
                    hull.pop();
                }
                hull.push(p);
            }
            hull.pop();
        }
        // Short sides are cut off, always the corner that bends least.
        while hull.len() > 4 {
            let n = hull.len();
            let lost = |i: usize| off_line(hull[i], hull[(i + n - 1) % n], hull[(i + 1) % n]);
            let near = |i: usize| far(hull[i], hull[(i + 1) % n]) < 22.;
            let least = (0..n)
                .filter(|i| near(*i) || near((i + n - 1) % n) || n > 12)
                .min_by(|a, b| lost(*a).total_cmp(&lost(*b)));
            match least.filter(|i| lost(*i) < 5. || n > 12) {
                Some(i) => hull.remove(i),
                None => break,
            };
        }
        hull
    }
}
pub(super) struct Wish {
    pub houses: usize,
    pub town: bool,
    pub at: Option<Flat>,
    pub yaw: Option<f64>,
    pub seed: u32,
}

/// How the streets of a place lie.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// Everything along one street, with a lane or two.
    Row,
    /// Two streets cross beside the market.
    Cross,
    /// A lane leads around the green, or a street runs into the square.
    Green,
}

/// A place where a house could stand: on the edge of a street or market.
#[derive(Clone, Copy)]
struct Front {
    /// Middle of the street and direction away from it.
    axis: Flat,
    edge: Flat,
    out: Flat,
    street: usize,
}

fn length(line: &[Flat]) -> f64 {
    line.windows(2).map(|w| far(w[0], w[1])).sum()
}
/// Point and direction at a length along a line.
pub(super) fn along(line: &[Flat], mut s: f64) -> (Flat, Flat) {
    let last = line.len() - 2;
    for (i, w) in line.windows(2).enumerate() {
        let long = far(w[0], w[1]);
        if s <= long || i == last {
            let d = sub(w[1], w[0]).map(|v| v / long.max(1e-9));
            return (add(w[0], s.min(long), d), d);
        }
        s -= long;
    }
    unreachable!()
}
fn cut(line: &[Flat], long: f64) -> Vec<Flat> {
    let mut out = vec![line[0]];
    let mut rest = long;
    for w in line.windows(2) {
        let d = far(w[0], w[1]);
        if rest <= d {
            let (p, _) = along(w, rest);
            if far(p, *out.last().unwrap()) > 1. || out.len() < 2 {
                out.push(p);
            }
            return out;
        }
        out.push(w[1]);
        rest -= d;
    }
    out
}

/// The points a script needs for a line, and the course they give.
fn course(line: &[Flat]) -> (Vec<Flat>, Vec<Flat>) {
    let points: Vec<Flat> = simple(line, 0.35)
        .iter()
        .map(|p| p.map(|v| (v * 100.).round() / 100.))
        .collect();
    let line = crate::world::ground::way(&points);
    (points, line)
}

struct Planner<'a> {
    map: &'a Map,
    wish: &'a Wish,
    rng: Rng,
    streets: Vec<Street>,
    market: Option<Market>,
}

pub(super) fn plan(map: &mut Map, wish: &Wish) -> Result<Plan> {
    let n = wish.houses as f64;
    let reach = if wish.town { 14. } else { 17. } * n.sqrt() + 30.;
    let middle = match wish.at {
        Some(at) => at,
        None => centre(map, reach)?,
    };
    let [x, y] = middle;
    let wide = 2.2 * reach + 60.;
    map.focus([x - wide, y - wide, x + wide, y + wide], 4.)?;
    let map: &Map = map;
    let some = [Shape::Green, Shape::Cross, Shape::Row][wish.seed as usize % 3];
    let shape = match (wish.town, wish.houses) {
        (false, ..=15) | (true, ..=9) => Shape::Row,
        (true, _) if some == Shape::Row => Shape::Cross,
        _ => some,
    };
    // Side streets take the houses that a short main street leaves over. On
    // difficult ground a long street alone finds more places.
    let share = match shape {
        Shape::Row if wish.houses <= 15 => 1.15,
        Shape::Row => 0.8,
        _ => 0.62,
    };
    let mut tries = vec![(shape, share)];
    if share < 1. {
        tries.extend([(Shape::Row, 0.95), (Shape::Row, 1.4)]);
    }
    let mut most: Option<(Planner<'_>, Vec<House>, Flat)> = None;
    let mut why = None;
    for (shape, share) in tries {
        let rng = Rng(seed("village", wish.seed));
        match lay(map, wish, rng, middle, reach, shape, share) {
            Ok(found) => {
                if most.as_ref().is_none_or(|m| found.1.len() > m.1.len()) {
                    most = Some(found);
                }
            }
            Err(e) => why = why.or(Some(e)),
        }
        if most.as_ref().is_some_and(|m| m.1.len() >= wish.houses) {
            break;
        }
    }
    let Some((mut p, mut best, middle)) = most else {
        return Err(why.unwrap_or_else(|| error("no room for a street here")));
    };
    if best.len() < wish.houses {
        return Err(error(format!(
            "{} of {} houses find a place here, use fewer houses, a larger or flatter ground, or at=x,y",
            best.len(),
            wish.houses
        )));
    }
    p.trim(&mut best);
    p.lead_out(&best);
    let fields = p.fields(&best);
    let mut plan = Plan {
        streets: vec![],
        market: p.market.clone(),
        houses: best,
        middle,
        fields,
        orchards: vec![],
        wall: None,
    };
    plan.streets = std::mem::take(&mut p.streets);
    plan.wall = Wall::new(&plan, wish.town);
    p.streets = std::mem::take(&mut plan.streets);
    if wish.town {
        let plots = p.plots(&plan);
        plan.fields.clear();
        // Every third one bears fruit trees.
        for (i, b) in plots.into_iter().enumerate() {
            let list = if i % 3 == 1 {
                &mut plan.orchards
            } else {
                &mut plan.fields
            };
            list.push(b);
        }
    }
    plan.streets = p.streets;
    Ok(plan)
}

/// Streets of one shape with as many houses as find a place.
fn lay<'a>(
    map: &'a Map,
    wish: &'a Wish,
    rng: Rng,
    middle: Flat,
    reach: f64,
    shape: Shape,
    share: f64,
) -> Result<(Planner<'a>, Vec<House>, Flat)> {
    let mut p = Planner {
        map,
        wish,
        rng,
        streets: vec![],
        market: None,
    };
    let middle = p.main(middle, reach, share)?;
    p.market(middle, shape == Shape::Green && !wish.town);
    let around = shape == Shape::Green && !wish.town && p.ring();
    if shape != Shape::Row {
        if wish.town {
            p.square();
        }
        if !around && (shape == Shape::Cross || !wish.town) {
            p.cross(middle, reach);
        }
    }
    let mut best: Vec<House> = vec![];
    // More lanes until all houses find a place.
    for round in 0..40 {
        // A house needs more than seven metres of a street, so that the first
        // few lanes are not enough and need no try.
        let more = reach * (1. + 0.05 * f64::from(round));
        if p.fronts().len() < 7 * wish.houses && p.lane(middle, more) {
            continue;
        }
        let houses = p.houses(middle);
        let done = houses.len() >= wish.houses;
        if houses.len() > best.len() || done {
            best = houses;
        }
        if done || !p.lane(middle, more) {
            break;
        }
    }
    Ok((p, best, middle))
}

/// Level dry ground, near a way if there is one, else near the middle.
fn centre(map: &Map, reach: f64) -> Result<Flat> {
    let [x0, y0, x1, y1] = map.area;
    let mid = [0.5 * (x0 + x1), 0.5 * (y0 + y1)];
    let size = (x1 - x0).max(y1 - y0);
    let mut list: Vec<(Flat, f64)> = vec![];
    for w in &map.ways {
        let long = length(&w.line);
        let n = (long / 12.) as usize;
        list.extend((1..n).map(|i| (along(&w.line, 12. * i as f64).0, 0.)));
    }
    let n = 26;
    for j in 0..n {
        for i in 0..n {
            let part = |i: usize| (i as f64 + 0.5) / f64::from(n as u32);
            let p = [mix(x0, x1, part(i)), mix(y0, y1, part(j))];
            list.push((p, if map.ways.is_empty() { 0. } else { 0.8 }));
        }
    }
    let score = |(p, extra): &(Flat, f64)| {
        let mut bad = *extra + 0.9 * far(*p, mid) / size;
        for ring in [0.12, 0.35, 0.65, 1.] {
            for i in 0..8 {
                let q = add(*p, ring * reach, heading(PI * f64::from(i) / 4. + ring));
                bad += if map.free(q, 6.) {
                    let [a, b] = map.slope(q, 6.);
                    0.5 * a.hypot(b)
                } else {
                    0.22 - 0.1 * ring
                };
            }
        }
        bad
    };
    let best = list
        .iter()
        .filter(|(p, _)| map.free(*p, 9.))
        .map(|c| (score(c), c.0))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|b| b.1)
        .ok_or_else(|| error("no dry and level place for a village here"))
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Planner<'_> {
    /// A street from `start`, step by step along the easiest ground.
    fn walk(
        &mut self,
        start: Flat,
        from: f64,
        long: f64,
        apart: f64,
        own: Option<usize>,
    ) -> Vec<Flat> {
        let bend = [self.rng.unit(), self.rng.unit()];
        let sway = if self.wish.town { 0.16 } else { 0.32 };
        let mut line = vec![start];
        let mut a = from;
        let n = (long / STEP).round().max(1.) as usize;
        for i in 0..n {
            let p = *line.last().unwrap();
            let t = STEP * i as f64;
            let want = from
                + sway * libm::sin(2. * PI * (t / 83. + bend[0]))
                + 0.4 * sway * libm::sin(2. * PI * (t / 37. + bend[1]))
                - sway * libm::sin(2. * PI * bend[0]);
            let mut best: Option<(f64, f64, Flat)> = None;
            for k in -5..=5 {
                let turn = 0.07 * f64::from(k);
                let b = a + turn;
                let q = add(p, STEP, heading(b));
                if !self.map.free(q, 7.) || !self.map.free(add(q, 8., heading(b)), 3.) {
                    continue;
                }
                let z = self.map.height(q);
                let grade = (z - self.map.height(p)).abs() / STEP;
                let next = (self.map.height(add(q, 2. * STEP, heading(b))) - z).abs() / (2. * STEP);
                // Across the street the ground should be level too.
                let [sx, sy] = self.map.slope(q, 4.);
                if grade > GRADE {
                    continue;
                }
                let close = |(j, s): (usize, &Street)| {
                    let near = off_lines(q, &s.line);
                    near < if Some(j) == own {
                        apart.min(0.8 * (t + STEP))
                    } else {
                        apart
                    }
                };
                if self.streets.iter().enumerate().any(close) {
                    continue;
                }
                let cost = 60. * grade * grade
                    + 40. * next * next
                    + 6. * (sx * sx + sy * sy)
                    + 1.5 * turn * turn
                    + 1.2 * (b - want).powi(2);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, b, q));
                }
            }
            let Some((_, b, q)) = best else { break };
            a = b;
            line.push(q);
        }
        line
    }

    /// The street everything hangs on: a way of the script or a new one along
    /// the slope or shore.
    fn main(&mut self, middle: Flat, reach: f64, share: f64) -> Result<Flat> {
        let width = if self.wish.town { 9. } else { 5. };
        let near = self.map.ways.iter().filter_map(|w| {
            let d = off_lines(middle, &w.line);
            (d < 0.35 * reach + 10. && length(&w.line) > 40.).then_some((d, w))
        });
        if let Some((_, w)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) {
            let long = length(&w.line);
            let n = (long / 2.) as usize;
            let all = (0..=n).map(|i| along(&w.line, 2. * i as f64).0);
            let on = all.min_by(|a, b| far(*a, middle).total_cmp(&far(*b, middle)));
            self.streets.push(Street {
                points: vec![],
                line: w.line.clone(),
                width: w.width,
                main: true,
                given: true,
                country: false,
                used: long,
            });
            return Ok(on.unwrap_or(middle));
        }
        let [sx, sy] = self.map.slope(middle, 14.);
        let steep = sx.hypot(sy);
        let mut a = match self.wish.yaw {
            Some(yaw) => yaw.to_radians(),
            None if steep > 0.03 => libm::atan2(sy, sx) + FRAC_PI_2,
            None => self.rng.between(0., PI),
        };
        if self.wish.yaw.is_none() {
            // Along a shore rather than into the water.
            let open = |a: f64| {
                let d = heading(a);
                let ways = [-1., 1.].map(|k| {
                    (1..14)
                        .take_while(|i| self.map.free(add(middle, k * 8. * f64::from(*i), d), 8.))
                        .count()
                });
                ways[0].min(ways[1])
            };
            let turns = (0..12).map(|i| a + PI * f64::from(i) / 12.);
            let best = turns.clone().map(open).max().unwrap_or(0);
            if open(a) + 3 < best {
                a = turns.clone().find(|b| open(*b) == best).unwrap_or(a);
            }
        }
        let long = share * reach;
        let ahead = self.walk(middle, a, long, 0., None);
        let mut line = self.walk(middle, a + PI, long, 0., None);
        line.reverse();
        line.extend(&ahead[1..]);
        if line.len() < 4 {
            return Err(error(
                "no room for a street here, use a flatter or drier place with at=x,y",
            ));
        }
        let (points, line) = course(&line);
        let used = length(&line);
        self.streets.push(Street {
            points,
            line,
            width,
            main: true,
            given: false,
            country: false,
            used,
        });
        Ok(middle)
    }

    /// An open place beside the main street with houses on its other sides.
    fn market(&mut self, middle: Flat, wide: bool) {
        let n = self.wish.houses;
        if n < 6 {
            return;
        }
        let grow = (n as f64 / 40.).clamp(0., 1.);
        let size = if self.wish.town {
            [mix(24., 38., grow), mix(16., 20., grow)]
        } else if wide {
            [mix(24., 34., grow), mix(16., 22., grow)]
        } else {
            [mix(18., 28., grow), mix(13., 19., grow)]
        };
        let street = &self.streets[0];
        let long = length(&street.line);
        let base = (0..=(long / 2.) as usize)
            .map(|i| 2. * i as f64)
            .min_by(|a, b| {
                let d = |s: f64| far(along(&street.line, s).0, middle);
                d(*a).total_cmp(&d(*b))
            })
            .unwrap_or(0.);
        let mut best: Option<(f64, Market)> = None;
        for shift in [0., -8., 8., -16., 16., -26., 26.] {
            let s = base + shift;
            if s < 0.6 * size[0] || s > long - 0.6 * size[0] {
                continue;
            }
            // The mean direction along the whole side.
            let (a, b) = (
                along(&street.line, s - 0.5 * size[0]).0,
                along(&street.line, s + 0.5 * size[0]).0,
            );
            let d = sub(b, a).map(|v| v / far(a, b));
            for side in [1., -1.] {
                let out = left(d).map(|v| side * v);
                let on = add([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], 0., d);
                // The bend of the street may reach into the place.
                let block = Block {
                    mid: add(on, 0.5 * size[1] + 0.2 * street.width, out),
                    dir: d,
                    half: size.map(|v| 0.5 * v),
                };
                if !block
                    .wider(3.)
                    .grid(5.)
                    .iter()
                    .all(|p| self.map.free(*p, 1.))
                {
                    continue;
                }
                let [low, high, _] = self.map.levels(&block);
                let bad = high - low + 0.03 * shift.abs() + 0.2 * self.rng.unit();
                if high - low < 3.2 && best.as_ref().is_none_or(|b| bad < b.0) {
                    best = Some((bad, Market { block, out }));
                }
            }
        }
        self.market = best.map(|b| b.1);
    }

    fn push(&mut self, line: &[Flat], width: f64) {
        let (points, line) = course(line);
        let used = length(&line);
        self.streets.push(Street {
            points,
            line,
            width,
            main: false,
            given: false,
            country: false,
            used,
        });
    }
    /// Whether a street may run along these points.
    fn passes(&self, line: &[Flat], room: f64) -> bool {
        line.windows(2).all(|w| {
            let long = far(w[0], w[1]);
            let n = (long / 3.).ceil().max(1.) as usize;
            let d = sub(w[1], w[0]);
            (0..=n).all(|i| self.map.free(add(w[0], i as f64 / n as f64, d), room))
                && (self.map.height(w[1]) - self.map.height(w[0])).abs() < GRADE * long.max(4.)
        })
    }
    /// A lane around the far side of the green, from the main street and back.
    fn ring(&mut self) -> bool {
        let Some(m) = &self.market else { return false };
        let b = m.block;
        let [hx, hy] = b.half;
        let turn = if dot(left(b.dir), m.out) > 0. {
            1.
        } else {
            -1.
        };
        let at = |x: f64, y: f64| b.at(x, turn * y);
        let main = &self.streets[0].line;
        let meet = |x: f64| {
            let p = at(x, -hy);
            let n = length(main) as usize;
            let all = (0..=n).map(|i| along(main, i as f64).0);
            all.min_by(|a, b| far(*a, p).total_cmp(&far(*b, p)))
                .unwrap_or(p)
        };
        let side = hx + 4.;
        let line = vec![
            meet(-side - 5.),
            at(-side - 1., -0.4 * hy),
            at(-side, 0.55 * hy),
            at(-hx + 1., hy + 3.4),
            at(0., hy + 4.),
            at(hx - 1., hy + 3.4),
            at(side, 0.55 * hy),
            at(side + 1., -0.4 * hy),
            meet(side + 5.),
        ];
        let fits = self.passes(&line, 4.);
        if fits {
            self.push(&line, 3.4);
        }
        fits
    }
    /// A street that starts at the far side of the square.
    fn square(&mut self) {
        let Some(m) = &self.market else { return };
        let (b, out) = (m.block, m.out);
        let long = self.rng.between(55., 90.);
        for shift in [0., 0.45, -0.45] {
            let start = add(add(b.mid, b.half[1] - 0.2, out), shift * b.half[0], b.dir);
            let line = self.walk(start, libm::atan2(out[1], out[0]), long, 0., None);
            if length(&line) > 40. {
                self.push(&line, 6.4);
                return;
            }
        }
    }
    /// A second street across the main one, beside the market.
    fn cross(&mut self, middle: Flat, reach: f64) {
        let town = self.wish.town;
        let width = if town { 6.4 } else { 4. };
        let goal = self.market.as_ref().map_or(middle, |m| m.block.mid);
        let aside = self
            .market
            .as_ref()
            .map_or(0., |m| m.block.half[0] + 0.5 * width + 1.5);
        let main = self.streets[0].line.clone();
        let mut spots: Vec<(f64, Flat, Flat)> = (0..(length(&main) / 3.) as usize)
            .map(|i| along(&main, 3. * i as f64))
            .filter(|(p, d)| {
                // Beside the place, not into it.
                self.market.as_ref().is_none_or(|m| {
                    (0..9)
                        .all(|k| m.block.off(add(*p, 4. * f64::from(k), m.out)) >= 0.5 * width + 1.)
                        && dot(sub(*p, m.block.mid), m.block.dir).abs() >= aside
                }) && d[0].is_finite()
            })
            .map(|(p, d)| (far(p, goal), p, d))
            .collect();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, p, d) in spots.into_iter().take(8) {
            let out = left(d);
            let a = libm::atan2(out[1], out[0]);
            let long = (if town { 0.62 } else { 0.55 } * reach).max(45.);
            let lines = [a, a + PI].map(|a| self.walk(p, a, long, 24., Some(0)));
            if lines.iter().all(|l| length(l) > 28.) {
                for line in lines {
                    self.push(&line, width);
                }
                return;
            }
        }
    }

    /// One more lane, as near to the middle as possible.
    fn lane(&mut self, middle: Flat, reach: f64) -> bool {
        let town = self.wish.town;
        let apart = if town { 34. } else { 40. };
        let long = if town { [45., 95.] } else { [40., 110.] };
        let mut starts = vec![];
        for (i, s) in self.streets.iter().enumerate() {
            let total = length(&s.line);
            let mut t = 12.;
            while t < total - 6. {
                let (p, d) = along(&s.line, t);
                let score = far(p, middle) + if s.main { 0. } else { 22. };
                if far(p, middle) < reach {
                    starts.push((score, i, p, d));
                }
                t += 4.;
            }
        }
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i, p, d) in starts {
            // Two mouths on the same side keep their distance, opposite ones too.
            let mouths = self.streets.iter().filter(|s| !s.main || s.given);
            if mouths
                .skip(usize::from(self.streets[0].given))
                .any(|s| far(s.line[0], p) < 0.9 * apart)
            {
                continue;
            }
            let first = if self.rng.unit() < 0.5 { 1. } else { -1. };
            for side in [first, -first] {
                let out = left(d).map(|v| side * v);
                let lean = self.rng.between(-0.22, 0.22);
                let a = libm::atan2(out[1], out[0]) + lean;
                if self.market.as_ref().is_some_and(|m| {
                    (0..8).any(|k| m.block.off(add(p, 4. * f64::from(k), heading(a))) < 9.)
                }) {
                    continue;
                }
                let want = self.rng.between(long[0], long[1]);
                let line = self.walk(p, a, want, apart, Some(i));
                if length(&line) < 26. {
                    continue;
                }
                // A town closes its blocks: the end runs on to a street close by.
                let mut line = line;
                let end = *line.last().unwrap();
                let before = line[line.len() - 2];
                let ahead = sub(end, before).map(|v| v / far(end, before));
                let mut join: Option<(f64, Flat)> = None;
                for s in &self.streets {
                    let total = length(&s.line);
                    for k in 0..=(total / 3.) as usize {
                        let (q, _) = along(&s.line, 3. * k as f64);
                        let gap = far(q, end);
                        let to = sub(q, end).map(|v| v / gap.max(1e-9));
                        let grade = (self.map.height(q) - self.map.height(end)).abs() / gap.max(1.);
                        if gap > 6.
                            && gap < 1.35 * apart
                            && dot(to, ahead) > 0.5
                            && grade < GRADE
                            && join.is_none_or(|j| gap < j.0)
                        {
                            join = Some((gap, q));
                        }
                    }
                }
                if let Some((gap, q)) = join {
                    let to = sub(q, end).map(|v| v / gap);
                    let n = (gap / STEP) as usize;
                    let clear = (1..=n).all(|k| {
                        let p = add(end, STEP * k as f64, to);
                        let off = |m: &Market| m.block.off(p) > 6.;
                        self.map.free(p, 5.) && self.market.as_ref().is_none_or(off)
                    });
                    if clear {
                        line.push(q);
                    }
                }
                let (points, line) = course(&line);
                let used = length(&line);
                self.streets.push(Street {
                    points,
                    line,
                    width: if town { 6.4 } else { 3.2 },
                    main: false,
                    given: false,
                    country: false,
                    used,
                });
                return true;
            }
        }
        false
    }

    fn fronts(&self) -> Vec<Front> {
        let mut list = vec![];
        for (i, s) in self.streets.iter().enumerate() {
            let long = length(&s.line);
            let mut t = 3.;
            while t < long - 1. {
                let (p, d) = along(&s.line, t);
                for side in [1., -1.] {
                    let out = left(d).map(|v| side * v);
                    list.push(Front {
                        axis: p,
                        edge: add(p, 0.5 * s.width, out),
                        out,
                        street: i,
                    });
                }
                t += 1.;
            }
        }
        if let Some(m) = &self.market {
            let b = &m.block;
            let sides = [
                (m.out, b.half[1], b.half[0], b.dir),
                (b.dir, b.half[0], b.half[1], m.out),
                (b.dir.map(|v| -v), b.half[0], b.half[1], m.out),
            ];
            for (out, deep, wide, dir) in sides {
                let mut t = -wide + 3.;
                while t < wide - 2. {
                    let edge = add(add(b.mid, deep, out), t, dir);
                    list.push(Front {
                        axis: add(edge, -2., out),
                        edge,
                        out,
                        street: usize::MAX,
                    });
                    t += 1.;
                }
            }
        }
        list
    }

    /// What the village needs, the most important first.
    fn needs(&self) -> Vec<Use> {
        let n = self.wish.houses;
        let town = self.wish.town;
        let mut list = vec![];
        let mut want = |usage: Use, from: usize| {
            if n >= from {
                list.push(usage);
            }
        };
        want(Use::Church, 12);
        if town {
            want(Use::Hall, 16);
        }
        want(Use::Inn, 6);
        want(Use::Smithy, 8);
        want(Use::Bakery, 10);
        want(Use::Store, 14);
        if town {
            want(Use::Inn, 60);
            want(Use::Smithy, 50);
            want(Use::Bakery, 45);
        }
        let farms = if town { 0 } else { (n / 7).clamp(1, 9) };
        list.truncate(n);
        let homes = n.saturating_sub(list.len() + 2 * farms);
        list.extend(vec![Use::Home; homes]);
        for _ in 0..farms {
            list.extend([Use::Farm, Use::Barn]);
        }
        list.truncate(n);
        list
    }

    fn houses(&self, middle: Flat) -> Vec<House> {
        let mut fronts = self.fronts();
        let town = self.wish.town;
        let mut rng = Rng(seed("houses", self.wish.seed));
        let mut done: Vec<House> = vec![];
        let mut counts: BTreeMap<Use, usize> = BTreeMap::new();
        let heart = self.market.as_ref().map_or(middle, |m| m.block.mid);
        let size = 6. * (self.wish.houses as f64).sqrt();
        for usage in self.needs() {
            let k = counts.entry(usage).or_insert(0);
            // A place builds the same few houses again and again.
            let all = match usage {
                Use::Home => (self.wish.houses / 3).clamp(4, 14),
                _ => 1,
            };
            let look = *k % all;
            *k += 1;
            let mut own = Rng(seed(usage.name(), self.wish.seed ^ (look as u32 * 7919)));
            // Offset by the seed, so that not every village starts alike.
            let n = look + (self.wish.seed % 6) as usize;
            let plan = design(usage, town, n, look % 2 == 0, &mut own);
            let farm = done.last().filter(|h| h.usage == Use::Farm).map(|h| h.at);
            let phase = rng.unit();
            let score = |f: &Front| {
                let d = far(f.edge, heart);
                match usage {
                    Use::Church | Use::Hall | Use::Inn => d,
                    Use::Smithy => (d - 1.6 * size).abs() + 8. * phase,
                    Use::Bakery | Use::Store => (d - 0.5 * size).abs() + 14. * phase,
                    // A barn stands beside its farm.
                    Use::Barn => farm.map_or(d, |p| far(p, f.edge)),
                    Use::Farm => (d - 4.2 * size).abs(),
                    Use::Home => d,
                }
            };
            let mut order: Vec<_> = fronts.iter().map(|f| (score(f), f)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            let back = if town {
                rng.between(0.6, 1.2)
            } else if matches!(usage, Use::Farm | Use::Barn) {
                rng.between(4., 8.)
            } else {
                rng.between(2.4, 5.5)
            };
            let gap = if town {
                rng.between(0.1, 1.2)
            } else {
                rng.between(2.2, 6.)
            };
            let place = order
                .iter()
                .find_map(|(_, f)| self.fit(f, usage, &plan, back, gap, &done));
            if let Some(mut house) = place {
                house.look = look;
                // Nothing else fits where it stands.
                let inside = |f: &Front| {
                    let p = add(f.edge, 0.05, f.out);
                    house.rooms.iter().any(|b| b.off(p) == 0.)
                };
                fronts.retain(|f| !inside(f));
                done.push(house);
            }
        }
        // Yards behind the houses, as deep as the neighbours allow.
        for i in 0..done.len() {
            done[i].yard = self.yard(&done, i);
        }
        done
    }

    fn fit(
        &self,
        f: &Front,
        usage: Use,
        plan: &Design,
        back: f64,
        gap: f64,
        done: &[House],
    ) -> Option<House> {
        // The door side looks at the street.
        let dir = left(f.out).map(|v| -v);
        let at = add(f.edge, back - plan.front, f.out);
        let rooms: Vec<_> = plan.rects.iter().map(|r| Block::new(at, dir, *r)).collect();
        let [x0, x1, y0, y1] = plan.bounds();
        let graves = (usage == Use::Church)
            .then(|| {
                let sides = [
                    [x0 - 17., x0 - 0.8, y0, y0 + 20.],
                    [x1 + 0.8, x1 + 17., y0, y0 + 20.],
                    [x0, x1, y1 + 0.8, y1 + 15.],
                ];
                let ok = |b: &Block| {
                    let [low, high, _] = self.map.levels(b);
                    high - low < 4. && self.open(b, f, done, 0.6)
                };
                sides.iter().map(|r| Block::new(at, dir, *r)).find(ok)
            })
            .flatten();
        if usage == Use::Church && graves.is_none() {
            return None;
        }
        if !rooms.iter().all(|b| self.open(b, f, done, gap)) {
            return None;
        }
        let door = add(f.edge, back, f.out);
        let porch = Block::new(door, dir, [-2., 2., -back, 0.]);
        let blocked = |h: &House| {
            h.rooms.iter().any(|b| b.meets(&porch)) || h.graves.is_some_and(|b| b.meets(&porch))
        };
        if done.iter().any(blocked) {
            return None;
        }
        // The floor lies between the ground below the house and the street.
        let whole = Block::new(at, dir, [x0, x1, y0, y1]);
        let [low, high, mean] = self.map.levels(&whole);
        let road = self.map.height(f.edge);
        if high - low > 3.4 {
            return None;
        }
        let give = 0.1 * back + 0.1;
        let floor = mean.clamp(road - give, road + give);
        if (floor - mean).abs() > 1.4 {
            return None;
        }
        let corners = |b: &Block| b.corners().map(|p| far(p, at));
        let all = rooms.iter().chain(&graves).flat_map(corners);
        // The way to the door ends at the street.
        let reach = all.fold(far(at, f.axis) + 3., f64::max);
        Some(House {
            reach,
            usage,
            look: 0,
            design: plan.clone(),
            at,
            yaw: libm::atan2(dir[1], dir[0]).to_degrees(),
            floor: ((floor - mean).abs() > 0.08).then_some(floor),
            rooms,
            door,
            street: f.axis,
            yard: None,
            graves,
        })
    }

    /// Whether a block lies free beside streets, market, water and houses.
    fn open(&self, b: &Block, front: &Front, done: &[House], gap: f64) -> bool {
        let reach = b.half[0].hypot(b.half[1]);
        let wide = b.wider(gap);
        for h in done {
            if far(h.at, b.mid) > reach + h.reach + gap + 1. {
                continue;
            }
            let near = |o: &Block| {
                far(o.mid, b.mid) < reach + o.half[0].hypot(o.half[1]) + gap + 1. && o.meets(&wide)
            };
            if h.rooms.iter().any(near) || h.graves.iter().any(near) || near(&h.porch()) {
                return false;
            }
        }
        if self
            .market
            .as_ref()
            .is_some_and(|m| m.block.wider(0.8).meets(b))
        {
            return false;
        }
        for (i, s) in self.streets.iter().enumerate() {
            let room = 0.5 * s.width + if i == front.street { 0.4 } else { 1. };
            for w in s.line.windows(2) {
                let long = far(w[0], w[1]);
                if off_line(b.mid, w[0], w[1]) > reach + room {
                    continue;
                }
                let strip = Block {
                    mid: [0.5 * (w[0][0] + w[1][0]), 0.5 * (w[0][1] + w[1][1])],
                    dir: sub(w[1], w[0]).map(|v| v / long.max(1e-9)),
                    half: [0.5 * long + 0.3, room],
                };
                if strip.meets(b) {
                    return false;
                }
            }
        }
        b.grid(4.).iter().all(|p| self.map.free(*p, 1.5))
    }

    fn yard(&self, done: &[House], i: usize) -> Option<Block> {
        let h = &done[i];
        if matches!(h.usage, Use::Church | Use::Hall) {
            return None;
        }
        let dir = left(h.out());
        let [x0, x1, _, y1] = h.design.bounds();
        let front = Front {
            axis: h.street,
            edge: h.street,
            out: h.out().map(|v| -v),
            street: usize::MAX,
        };
        let others = |b: &Block| {
            let meets = |(j, o): (usize, &House)| {
                j != i
                    && (o.rooms.iter().any(|r| r.wider(0.6).meets(b))
                        || o.graves.is_some_and(|r| r.wider(0.6).meets(b))
                        || o.yard.is_some_and(|r| r.wider(0.4).meets(b))
                        || o.porch().meets(b))
            };
            !done.iter().enumerate().any(meets) && self.open(b, &front, &[], 0.)
        };
        let deep = match h.usage {
            Use::Farm => [16., 12., 9., 6.],
            _ if self.wish.town => [9., 7., 5., 4.],
            _ => [13., 10., 7., 5.],
        };
        // Behind the house, else behind a part of it or beside it.
        let [a, b] = [x0 + 0.4, x1 - 0.4];
        let mid = 0.5 * (a + b);
        let mut spots = vec![];
        for [a, b] in [
            [a, b],
            [a, mid + 1.],
            [mid - 1., b],
            [a - 2., mid],
            [mid, b + 2.],
        ] {
            spots.extend(deep.map(|d| [a, b, y1 + 0.5, y1 + 0.5 + d]));
        }
        let y0 = h.design.front + 1.5;
        for wide in [8., 6., 4.5] {
            let to = (y0 + 9.).min(y1);
            spots.extend([
                [x0 - 0.9 - wide, x0 - 0.9, y0, to],
                [x1 + 0.9, x1 + 0.9 + wide, y0, to],
            ]);
        }
        spots
            .into_iter()
            .filter(|r| r[1] - r[0] > 4. && r[3] - r[2] > 3.9)
            .map(|r| Block::new(h.at, dir, r))
            .find(|b| {
                let [low, high, _] = self.map.levels(b);
                high - low < 3. && others(b)
            })
    }

    /// Country roads lead from both ends of the main street to the edge of
    /// the ground, in a town through a gate.
    fn lead_out(&mut self, houses: &[House]) {
        if self.streets[0].given || self.wish.houses < 6 {
            return;
        }
        let line = self.streets[0].line.clone();
        let n = line.len();
        for [end, before] in [[line[n - 1], line[n - 2]], [line[0], line[1]]] {
            let d = sub(end, before);
            let road = self.walk(end, libm::atan2(d[1], d[0]), 700., 0., None);
            let free = |p: &Flat| {
                let near = |b: &Block| b.off(*p) < 4.;
                let meets = |h: &House| h.rooms.iter().chain(&h.yard).chain(&h.graves).any(near);
                !houses.iter().any(meets)
            };
            let road: Vec<Flat> = road.into_iter().take_while(free).collect();
            if road.len() > 3 {
                self.push(&road, 3.6);
                if let Some(s) = self.streets.last_mut() {
                    s.country = true;
                    s.used = 0.;
                }
            }
        }
    }

    /// Kitchen gardens on the open ground between the houses of a town.
    fn plots(&self, plan: &Plan) -> Vec<Block> {
        let (ring, edge) = match &plan.wall {
            Some(w) => (w.line.clone(), 5.),
            None => (plan.ring(1.), 0.),
        };
        let within = |p: Flat| {
            let n = ring.len();
            inside(&ring, p) && (0..n).all(|i| off_line(p, ring[i], ring[(i + 1) % n]) > edge)
        };
        let nowhere = Front {
            axis: [0.; 2],
            edge: [0.; 2],
            out: [0.; 2],
            street: usize::MAX,
        };
        let size = |k: usize| ring.iter().map(move |p| p[k]);
        let low = [0, 1].map(|k| size(k).fold(f64::INFINITY, f64::min));
        let high = [0, 1].map(|k| size(k).fold(f64::NEG_INFINITY, f64::max));
        let mut done: Vec<Block> = vec![];
        for half in [[7., 10.], [5., 7.]] {
            for j in 0..((high[1] - low[1]) / 6.) as usize {
                for i in 0..((high[0] - low[0]) / 6.) as usize {
                    let mid = [low[0] + 6. * i as f64, low[1] + 6. * j as f64];
                    let near = plan
                        .houses
                        .iter()
                        .min_by(|a, b| far(a.at, mid).total_cmp(&far(b.at, mid)));
                    let Some(near) = near else { return done };
                    let b = Block {
                        mid,
                        dir: heading(near.yaw.to_radians()),
                        half,
                    };
                    let [bottom, top, _] = self.map.levels(&b);
                    let yard = |h: &House| h.yard.is_some_and(|y| y.wider(1.2).meets(&b));
                    if done.len() < 3 + plan.houses.len() / 7
                        && b.corners().iter().all(|p| within(*p))
                        && top - bottom < 3.
                        && !done.iter().any(|o| o.wider(3.).meets(&b))
                        && !plan.houses.iter().any(yard)
                        && self.open(&b, &nowhere, &plan.houses, 2.)
                    {
                        done.push(b);
                    }
                }
            }
        }
        done
    }

    /// Fields behind the farms and at the edge of the village.
    fn fields(&mut self, houses: &[House]) -> Vec<Block> {
        let mut done: Vec<Block> = vec![];
        let nowhere = Front {
            axis: [0.; 2],
            edge: [0.; 2],
            out: [0.; 2],
            street: usize::MAX,
        };
        for h in houses.iter().filter(|h| h.usage == Use::Farm) {
            let mut left_over = 2;
            let from = h.yard.unwrap_or(h.rooms[0]);
            for size in [[17., 24.], [13., 18.], [10., 13.], [8., 9.]] {
                for ring in 0..7 {
                    for k in 0..10 {
                        if left_over == 0 {
                            break;
                        }
                        let a = h.yaw.to_radians() + FRAC_PI_2 + 0.63 * f64::from(k);
                        let far = size[1] + 9. + 9. * f64::from(ring);
                        let b = Block {
                            mid: add(from.mid, far, heading(a)),
                            dir: heading(h.yaw.to_radians()),
                            half: size,
                        };
                        let [low, high, _] = self.map.levels(&b);
                        let yards = |h: &House| h.yard.is_some_and(|y| y.wider(1.5).meets(&b));
                        if high - low < 5.
                            && !done.iter().any(|o| o.wider(2.5).meets(&b))
                            && !houses.iter().any(yards)
                            && self.open(&b, &nowhere, houses, 2.)
                        {
                            done.push(b);
                            left_over -= 1;
                        }
                    }
                }
            }
        }
        done
    }

    /// Lanes end behind their last house, those without one go.
    fn trim(&mut self, houses: &mut [House]) {
        let mut used = vec![0.; self.streets.len()];
        for h in houses.iter() {
            for (i, s) in self.streets.iter().enumerate() {
                let long = length(&s.line);
                if off_lines(h.street, &s.line) > 0.3 {
                    continue;
                }
                let n = long as usize;
                let at = (0..=n)
                    .map(|k| k as f64)
                    .min_by(|a, b| {
                        let d = |t: f64| far(along(&s.line, t).0, h.street);
                        d(*a).total_cmp(&d(*b))
                    })
                    .unwrap_or(0.);
                used[i] = f64::max(used[i], at + if self.wish.town { 6. } else { 9. });
            }
        }
        // A lane also reaches the mouths of others.
        for i in (0..self.streets.len()).rev() {
            if used[i] == 0. {
                continue;
            }
            let start = self.streets[i].line[0];
            for (j, s) in self.streets[..i].iter().enumerate() {
                if off_lines(start, &s.line) < 0.5 {
                    let n = length(&s.line) as usize;
                    let at = (0..=n)
                        .map(|k| k as f64)
                        .min_by(|a, b| {
                            let d = |t: f64| far(along(&s.line, t).0, start);
                            d(*a).total_cmp(&d(*b))
                        })
                        .unwrap_or(0.);
                    used[j] = f64::max(used[j], at + 3.);
                }
            }
        }
        // Whether the end of a street meets another one.
        let joined: Vec<bool> = (0..self.streets.len())
            .map(|i| {
                let end = *self.streets[i].line.last().unwrap();
                let others = self.streets.iter().enumerate().filter(|(j, _)| *j != i);
                others
                    .into_iter()
                    .any(|(_, s)| off_lines(end, &s.line) < 1.)
            })
            .collect();
        let mut i = 0;
        self.streets.retain_mut(|s| {
            let long = length(&s.line);
            let end = used[i];
            let rest = if joined[i] { 14. } else { 2. };
            i += 1;
            if s.main {
                return true;
            }
            // Only a few metres of a lane that meets another street are left.
            if end > 0. && end < long - rest {
                (s.points, s.line) = course(&cut(&s.line, end));
            }
            s.used = length(&s.line);
            end > 0. && s.line.len() > 1
        });
    }
}
