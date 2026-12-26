//! Can doors, gates and lids move? A leaf sweeps a sector of a circle in the
//! plane across its hinge. A box nearby is cut to that sector, and what is
//! left of it tells whether and when the leaf meets it. No step by step.
use super::body::{Block, Hall};
use super::*;
use crate::world::usable::{Usage, Way};

/// A leaf may brush this close past something.
const SLACK: f64 = 0.02;
/// Thresholds, rugs and uneven slabs below a leaf.
const LOW: f64 = 0.04;
/// Halves of a turn are looked at in parts of this many degrees.
const PART: f64 = 80.;

type Point = [f64; 2];

/// The part of a convex outline with `a x + b y >= c`.
fn cut(shape: &[Point], [a, b]: Point, c: f64) -> Vec<Point> {
    let out = |p: &Point| a * p[0] + b * p[1] - c;
    let mut list = Vec::with_capacity(shape.len() + 1);
    for (i, p) in shape.iter().enumerate() {
        let q = &shape[(i + 1) % shape.len()];
        let (u, v) = (out(p), out(q));
        if u >= 0. {
            list.push(*p);
        }
        if (u > 0.) != (v > 0.) && u != v {
            let t = u / (u - v);
            list.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    list
}
/// Distance from the middle to a convex outline.
fn near(shape: &[Point]) -> f64 {
    let mut inside = shape.len() > 2;
    let mut best = f64::INFINITY;
    let mut side = 0.;
    for (i, p) in shape.iter().enumerate() {
        let q = shape[(i + 1) % shape.len()];
        let d = [q[0] - p[0], q[1] - p[1]];
        let turn = p[0] * d[1] - p[1] * d[0];
        if turn * side < 0. {
            inside = false;
        }
        if turn != 0. {
            side = turn;
        }
        let long = d[0] * d[0] + d[1] * d[1];
        let t = if long > 0. {
            (-(p[0] * d[0] + p[1] * d[1]) / long).clamp(0., 1.)
        } else {
            0.
        };
        best = best.min((p[0] + t * d[0]).hypot(p[1] + t * d[1]));
    }
    if inside { 0. } else { best }
}

/// A leaf seen along its hinge, which stands in the middle. Turned so that it
/// opens towards +Y: its length along X and the range of its thickness.
struct Leaf {
    long: [f64; 2],
    front: f64,
    back: f64,
    /// Degrees until it is open.
    angle: f64,
}
impl Leaf {
    /// Degrees after which it meets an outline, if it does.
    fn meets(&self, shape: &[Point]) -> Option<f64> {
        // A leaf that turns around its middle has two halves.
        let halves = [
            (1., self.long[1], self.front),
            (-1., -self.long[0], -self.back),
        ];
        halves
            .into_iter()
            .filter(|(_, long, _)| *long > 0.05)
            .filter_map(|(side, long, front)| {
                let turned: Vec<_> = shape.iter().map(|[x, y]| [side * x, side * y]).collect();
                self.half(&turned, long, front)
            })
            .reduce(f64::min)
    }
    fn half(&self, shape: &[Point], long: f64, front: f64) -> Option<f64> {
        let reach = long.hypot(front.abs()) - SLACK;
        let parts = (self.angle / PART).ceil().max(1.);
        for i in 0..parts as usize {
            let [from, to] = [0., 1.].map(|k| self.angle * (i as f64 + k) / parts);
            let turn = |a: f64| {
                let (s, c) = libm::sincos(a.to_radians());
                [-s, c]
            };
            // In front of the leaf at the start and behind it at the end.
            let n = turn(from);
            let slack = if i == 0 { SLACK } else { 0. };
            let rest = cut(shape, n, front + slack);
            let m = turn(to);
            let rest = cut(&rest, [-m[0], -m[1]], SLACK - front);
            // And on the side to which it reaches.
            let mid = turn(0.5 * (from + to) - 90.);
            let rest = cut(&rest, mid, 0.);
            if rest.len() < 3 || near(&rest) >= reach {
                continue;
            }
            // Where the front of the leaf touches a corner that it reaches.
            let first = rest
                .iter()
                .filter(|p| p[0].hypot(p[1]) < reach + 0.1)
                .map(|p| {
                    let d = p[0].hypot(p[1]).max(1e-6);
                    let own = (front / d).clamp(-1., 1.).asin();
                    (p[1].atan2(p[0]) - own).to_degrees().rem_euclid(360.)
                })
                .filter(|a| (from - 1.0..=to + 1.).contains(a))
                .fold(to, f64::min);
            return Some(first.max(from));
        }
        None
    }
}

/// Outline of a box: a middle, two axes and half its length along each.
fn outline(mid: Point, u: Point, v: Point, half: Point) -> Vec<Point> {
    [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
        .map(|[a, b]| [0, 1].map(|i| mid[i] + a * half[0] * u[i] + b * half[1] * v[i]))
        .to_vec()
}
/// Whether two outlines overlap by more than a joint.
fn overlap(a: &[Point], b: &[Point]) -> bool {
    [a, b].into_iter().all(|shape| {
        (0..shape.len()).all(|i| {
            let (p, q) = (shape[i], shape[(i + 1) % shape.len()]);
            let n = [q[1] - p[1], p[0] - q[0]];
            let long = n[0].hypot(n[1]).max(1e-12);
            let range = |s: &[Point]| {
                let all = s.iter().map(|p| (p[0] * n[0] + p[1] * n[1]) / long);
                all.fold([f64::MAX, f64::MIN], |r, v| [r[0].min(v), r[1].max(v)])
            };
            let ([a, b], [c, d]) = (range(a), range(b));
            b.min(d) - a.max(c) > 0.004
        })
    })
}

/// A moving part at its place in the scene.
struct Mover<'a> {
    owner: usize,
    usage: &'a Usage,
    /// Its closed boxes.
    blocks: Vec<Block>,
}

/// The frame of a swing: a point of the hinge, two axes across it and the
/// axis itself. Doors turn in the plan, lids in an upright plane.
struct Plane {
    pin: Vec3,
    u: Vec3,
    v: Vec3,
    axis: Vec3,
}
impl Plane {
    /// Outline of a box and its range along the axis. None if it is turned
    /// against the plane, as a crate beside a chest may be.
    fn flat(&self, b: &Block) -> Option<(Vec<Point>, [f64; 2])> {
        let [x, y] = b.axes();
        let mid = b.mid - self.pin;
        let along = mid.dot(self.axis);
        let flat = |w: Vec3| [w.dot(self.u), w.dot(self.v)];
        if self.axis.z.abs() > 0.99 {
            let shape = outline(flat(mid), flat(x), flat(y), [b.half.x, b.half.y]);
            return Some((shape, [along - b.half.z, along + b.half.z]));
        }
        let (own, long, half) = if x.dot(self.axis).abs() > 0.99 {
            (y, b.half.x, b.half.y)
        } else if y.dot(self.axis).abs() > 0.99 {
            (x, b.half.y, b.half.x)
        } else {
            return None;
        };
        let shape = outline(flat(mid), flat(own), flat(Vec3::Z), [half, b.half.z]);
        Some((shape, [along - long, along + long]))
    }
}

/// Things that hit something on their way.
pub(super) fn inspect(scene: &Scene<'_>, hall: &Hall<'_>) -> Vec<Finding> {
    let input = scene.input;
    let movers: Vec<_> = scene
        .items
        .iter()
        .enumerate()
        .filter_map(|(owner, item)| {
            let usage =
                (input.job.prototypes[item.place.model].usable.iter()).find(|u| u.way.moves())?;
            let model = &input.models[item.place.model];
            let blocks: Vec<_> = model
                .boxes
                .iter()
                .map(|b| Block::new(item.place, b.shape(), false, owner))
                .collect();
            (!blocks.is_empty()).then_some(Mover {
                owner,
                usage,
                blocks,
            })
        })
        .collect();
    if movers.is_empty() {
        return vec![];
    }
    // Closed doors by the squares they stand in.
    let mut closed = HashMap::<[i32; 2], Vec<usize>>::new();
    for (i, m) in movers.iter().enumerate() {
        for at in square(scene.items[m.owner].bounds) {
            closed.entry(at).or_default().push(i);
        }
    }
    let found = theo_geom::try_parts(
        movers.iter(),
        movers.len() * 500,
        |_| 1,
        |_, m| Ok::<_, std::convert::Infallible>(look(scene, hall, m, &movers, &closed)),
    )
    .unwrap_or_else(|e| match e {});
    // One finding for both leaves of a door.
    let mut done = HashSet::new();
    let list = movers.iter().zip(found);
    list.filter_map(|(m, f)| f.filter(|_| done.insert(scene.items[m.owner].group)))
        .collect()
}

fn look(
    scene: &Scene<'_>,
    hall: &Hall<'_>,
    m: &Mover<'_>,
    movers: &[Mover<'_>],
    closed: &HashMap<[i32; 2], Vec<usize>>,
) -> Option<Finding> {
    let item = &scene.items[m.owner];
    let inst = item.place;
    // Everything near that belongs to something else.
    let far = (item.bounds.max - item.bounds.min).length();
    let mid = (item.bounds.min + item.bounds.max) * 0.5;
    let area = Bounds {
        min: item.bounds.min - Vec3::splat(far),
        max: item.bounds.max + Vec3::splat(far),
    };
    let others = |b: &Block| scene.items[b.owner].group != item.group;
    let mut list = hall.within(mid, far + 0.5);
    let mut doors: Vec<_> = square(area)
        .filter_map(|s| closed.get(&s))
        .flatten()
        .collect();
    doors.sort_unstable();
    doors.dedup();
    list.extend(doors.into_iter().flat_map(|i| &movers[*i].blocks));
    list.retain(|b| others(b));
    let point = |p: [f64; 3]| inst.transform(Vec3::from_array(p));
    let mut first: Option<(f64, usize)> = None;
    let mut meet = |at: f64, owner: usize| {
        if first.is_none_or(|f| at < f.0) {
            first = Some((at, owner));
        }
    };
    let what = m.usage.kind.as_str();
    match &m.usage.way {
        Way::Turn {
            at, axis, angle, ..
        } => {
            let pin = point(*at);
            let mut axis = (point((Vec3::from_array(*at) + Vec3::from_array(*axis)).to_array())
                - pin)
                .normalize();
            if *angle < 0. {
                axis = -axis;
            }
            if axis.z.abs() < 0.99 && axis.z.abs() > 0.01 {
                return None;
            }
            for own in &m.blocks {
                // Along the leaf, away from the hinge.
                let mut u = own.mid - pin;
                u -= axis * u.dot(axis);
                let [x, y] = own.axes();
                let all = if axis.z.abs() > 0.99 {
                    [x, y]
                } else {
                    [
                        if x.dot(axis).abs() > y.dot(axis).abs() {
                            y
                        } else {
                            x
                        },
                        Vec3::Z,
                    ]
                };
                let best = if u.dot(all[0]).abs() >= u.dot(all[1]).abs() {
                    all[0]
                } else {
                    all[1]
                };
                let u = if u.dot(best) < 0. { -best } else { best };
                let plane = Plane {
                    pin,
                    u,
                    v: axis.cross(u),
                    axis,
                };
                let Some((shape, [low, high])) = plane.flat(own) else {
                    continue;
                };
                let range = |i: usize| {
                    let all = shape.iter().map(|p| p[i]);
                    all.fold([f64::MAX, f64::MIN], |r, v| [r[0].min(v), r[1].max(v)])
                };
                let ([a, b], [back, front]) = (range(0), range(1));
                let leaf = Leaf {
                    long: [a, b],
                    front,
                    back,
                    angle: angle.abs(),
                };
                let upright = plane.axis.z.abs() > 0.99;
                for o in &list {
                    let Some((other, [from, to])) = plane.flat(o) else {
                        continue;
                    };
                    let more = if upright && plane.axis.z > 0. {
                        LOW
                    } else {
                        SLACK
                    };
                    let less = if upright && plane.axis.z < 0. {
                        LOW
                    } else {
                        SLACK
                    };
                    if to < low + more || from > high - less {
                        continue;
                    }
                    // The box of an arch reaches into its own opening.
                    if !hall.loose[o.owner] && overlap(&shape, &other) {
                        continue;
                    }
                    if let Some(at) = leaf.meets(&other) {
                        meet(at, o.owner);
                    }
                }
                if upright {
                    let foot = own.mid.z - own.half.z;
                    for k in 1..=4 {
                        let part = f64::from(k) / 4.;
                        let (s, c) = libm::sincos((angle.abs() * part).to_radians());
                        let tip = pin + (plane.u * c + plane.v * s) * (b - 0.02);
                        if hall
                            .land_at([tip.x, tip.y])
                            .is_some_and(|z| (foot + LOW..own.mid.z + own.half.z).contains(&z))
                        {
                            meet(angle.abs() * part, usize::MAX);
                            break;
                        }
                    }
                }
            }
        }
        Way::Slide { by, .. } => {
            let way = point(*by) - point([0.; 3]);
            let long = way.length();
            if long < 1e-3 {
                return None;
            }
            for own in &m.blocks {
                let [x, y] = own.axes();
                // Its thin side, across the way.
                let (thin, half) = if own.half.x < own.half.y {
                    (x, own.half.x)
                } else {
                    (y, own.half.y)
                };
                let mut wide = Vec3::Z.cross(thin);
                if way.dot(wide) < 0. {
                    wide = -wide;
                }
                let flat = |w: Vec3| [w.dot(wide), w.z];
                let shape = |mid: Vec3| {
                    let half = [own.half.x.max(own.half.y), own.half.z];
                    outline(flat(mid), [1., 0.], [0., 1.], half)
                };
                let start = shape(own.mid);
                for o in &list {
                    let [p, q] = o.axes();
                    let deep = p.dot(thin).abs() * o.half.x + q.dot(thin).abs() * o.half.y;
                    let off = (o.mid - own.mid).dot(thin);
                    // It disappears in a wall that is thicker than itself.
                    let pocket = !hall.loose[o.owner] && off.abs() + half <= deep + SLACK;
                    if pocket || off.abs() + SLACK > deep + half {
                        continue;
                    }
                    let side = p.dot(wide).abs() * o.half.x + q.dot(wide).abs() * o.half.y;
                    let other = outline(flat(o.mid), [1., 0.], [0., 1.], [side, o.half.z - SLACK]);
                    if !hall.loose[o.owner] && overlap(&start, &other) {
                        continue;
                    }
                    let steps = (long / 0.05).ceil().max(1.) as usize;
                    let hit = (1..=steps).find(|k| {
                        let part = *k as f64 / steps as f64;
                        overlap(&shape(own.mid + way * part), &other)
                    });
                    if let Some(k) = hit {
                        meet(long * k as f64 / steps as f64, o.owner);
                    }
                }
            }
        }
        _ => return None,
    }
    let (at, owner) = first?;
    let turns = matches!(m.usage.way, Way::Turn { .. });
    let after = if turns {
        format!("after {} degrees", at.round())
    } else {
        format!("after {} m", say(at))
    };
    let own = if what.is_empty() { "it" } else { what };
    let other = scene.items.get(owner);
    let name = other.map_or("the ground".to_owned(), |o| scene.name(o));
    let help = if !turns {
        "shorten by= or move one of them"
    } else if !m.usage.way.upright() {
        "turn its at= side away from it, lower the angle or move one of them"
    } else if other.is_none() {
        "let it open to the other side or raise it"
    } else {
        "change its hinge or open side, lower the angle or move one of them"
    };
    let fix = format!("{own} meets {name} {after}, {help}");
    let mut f = Finding::new("door", mid, item.line, fix);
    f.model = scene.name(item);
    f.near = other.map(|o| o.line).filter(|n| *n > 0 && *n != item.line);
    if !turns {
        f.size = vec![at];
    }
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, h: f64) -> Vec<Point> {
        outline([x, y], [1., 0.], [0., 1.], [h, h])
    }
    #[test]
    fn a_leaf_meets_what_stands_in_its_sector() {
        let leaf = |angle: f64| Leaf {
            long: [0., 1.],
            front: 0.,
            back: -0.05,
            angle,
        };
        // Halfway round, then behind the open leaf, out of reach and behind
        // the closed one.
        let at = leaf(90.).meets(&square(0.5, 0.5, 0.05)).unwrap();
        assert!((38. ..41.).contains(&at), "{at}");
        assert_eq!(leaf(90.).meets(&square(-0.2, 0.5, 0.1)), None);
        assert_eq!(leaf(90.).meets(&square(0.8, 0.8, 0.05)), None);
        assert_eq!(leaf(90.).meets(&square(0.5, -0.3, 0.1)), None);
        // It reaches the same place when it opens all the way.
        assert!(leaf(170.).meets(&square(-0.4, 0.3, 0.1)).is_some());
        // Steps of a hundredth say the same about boxes all around.
        for i in 0..400 {
            let (a, b) = (f64::from(i % 20), f64::from(i / 20));
            let (x, y) = (0.13 * a - 1.3, 0.13 * b - 1.3);
            let shape = square(x, y, 0.06);
            let slow = (1..=600).any(|k| {
                let (s, c) = libm::sincos((0.2 * f64::from(k)).to_radians());
                (0..=100).any(|n| {
                    let r = 0.01 * f64::from(n);
                    (c * r - x).abs() < 0.03 && (s * r - y).abs() < 0.03
                })
            });
            let near = (1..=600).any(|k| {
                let (s, c) = libm::sincos((0.2 * f64::from(k)).to_radians());
                (0..=100).any(|n| {
                    let r = 0.01 * f64::from(n);
                    (c * r - x).abs() < 0.07 && (s * r - y).abs() < 0.07
                })
            });
            let hit = leaf(120.).meets(&shape).is_some();
            assert!((!slow || hit) && (!hit || near), "{x} {y}");
        }
    }
}
