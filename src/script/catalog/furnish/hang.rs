//! `doors=true` hangs doors in the openings of a finished house. Every style
//! draws its doorways in its own way, so the opening is measured in the
//! finished models. A door gets the hinge and the side on which its leaves
//! hit nothing.
use super::super::goods::doors::{Arch, LINING, Make, SUNK, thick};
use super::super::goods::{THINGS, Thing};
use super::*;

/// Planes across the wall in which an opening is measured, and how far before
/// the wall they begin.
const PLANE: f64 = 0.01;
const AHEAD: f64 = 0.7;
/// What stands farther into the opening is no frame but bars or a column.
const NARROWS: f64 = 0.22;
/// Lower doors are not for people.
const LOW: f64 = 1.85;
/// The casing reaches at most so far to the wall behind a portal.
const WIDEST: f64 = 0.3;

/// How far handles stand out from a leaf.
const GRIP: f64 = 0.1;

/// An opening in a wall, seen from its room.
#[derive(Clone, Debug)]
pub(in super::super) struct Gate {
    /// Middle of the opening at the face of the wall. X runs along the wall
    /// and Y into it.
    pub at: Vec3,
    pub yaw: f64,
    pub arch: Arch,
    pub deep: f64,
    pub style: String,
    pub outside: bool,
    pub room: [String; 2],
    pub line: usize,
    /// The line of the ruin around it, or nothing.
    pub ruin: String,
    /// Free floor of the room, a leaf belongs into the larger one.
    pub area: f64,
}
impl Gate {
    fn local(&self, p: Vec3) -> Vec3 {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        let d = p - self.at;
        Vec3::new(d.x * c + d.y * s, d.y * c - d.x * s, d.z)
    }
    fn world(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        [self.at.x + x * c - y * s, self.at.y + x * s + y * c]
    }
    /// The same opening from the other side of the wall.
    fn behind(&self) -> Self {
        let [x, y] = self.world([0., self.deep]);
        Self {
            at: Vec3::new(x, y, self.at.z),
            yaw: self.yaw + 180.,
            ..self.clone()
        }
    }
    /// Whether another gate is the other side of this one.
    fn meets(&self, o: &Self) -> bool {
        let turn = (self.yaw - o.yaw).rem_euclid(360.);
        let d = self.local(o.at);
        self.room[0] == o.room[0]
            && (turn - 180.).abs() < 1.
            && d.x.abs() < 0.3
            && d.z.abs() < 0.1
            && (-0.1..3.).contains(&d.y)
    }
}

/// What the finished walls leave free.
struct Free {
    /// For each plane how far something stands into the opening, and whether
    /// both sides of the opening are there.
    planes: Vec<(f64, [bool; 2])>,
    /// For each plane where the walls begin inside of the outline, or outside
    /// of it if less than 0: left, right and above.
    edges: Vec<[f64; 3]>,
    /// Half the width and the height of what is free in a straight line.
    clear: [f64; 2],
    /// Height of a step or threshold.
    foot: f64,
}
impl Free {
    fn new(world: &World, g: &Gate, sunk: f64) -> Self {
        let n = ((AHEAD + g.deep + 0.02) / PLANE).ceil() as usize;
        let mut planes = vec![(0_f64, [false; 2]); n];
        let mut edges = vec![[-WIDEST; 3]; n];
        let mut foot = 0_f64;
        let mut clear = [f64::INFINITY; 2];
        let a = &g.arch;
        let more = WIDEST + 0.02;
        let (wide, high) = (a.half + more, a.spring + a.rise + more);
        let far = Vec3::new(wide, g.deep + 0.1, high);
        world.around_gate(g.at, wide + AHEAD + g.deep, |t| {
            let t = t.map(|p| g.local(p));
            let lo = t[0].min(t[1]).min(t[2]);
            let hi = t[0].max(t[1]).max(t[2]);
            if lo.cmpgt(far).any() || hi.cmplt(Vec3::new(-wide, -AHEAD, -0.05)).any() {
                return;
            }
            let from = ((lo.y + AHEAD) / PLANE).ceil().max(0.) as usize;
            let to = ((hi.y + AHEAD) / PLANE).floor().min(n as f64 - 1.);
            if to < 0. {
                return;
            }
            for (i, plane) in planes
                .iter_mut()
                .enumerate()
                .take(to as usize + 1)
                .skip(from)
            {
                let y = i as f64 * PLANE - AHEAD;
                let mut ends = [[0.; 2]; 3];
                let mut k = 0;
                for j in 0..3 {
                    let (p, q) = (t[j], t[(j + 1) % 3]);
                    if (p.y > y) != (q.y > y) {
                        let s = (y - p.y) / (q.y - p.y);
                        ends[k] = [p.x + s * (q.x - p.x), p.z + s * (q.z - p.z)];
                        k += 1;
                    }
                }
                if k < 2 {
                    continue;
                }
                let [p, q] = [ends[0], ends[1]];
                let mut test = |s: f64| {
                    let at = [p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])];
                    if at[1] < 0.25 {
                        // Dust of the floor is no step.
                        if at[0].abs() < a.half - 0.08 && at[1] > foot && at[1] > 0. {
                            foot = at[1];
                        }
                        return;
                    }
                    let side = usize::from(at[0] > 0.);
                    if (0.5..1.8).contains(&at[1]) {
                        edges[i][side] = edges[i][side].max(a.half - at[0].abs());
                    } else if at[1] > 1.8 && at[0].abs() < 0.6 * a.half {
                        edges[i][2] = edges[i][2].max(a.top(at[0], 0.) - at[1]);
                    }
                    if (0.4..1.8).contains(&at[1]) {
                        clear[0] = clear[0].min(at[0].abs());
                    } else if at[1] > 1.8 && at[0].abs() < 0.6 * a.half {
                        clear[1] = clear[1].min(at[1]);
                    }
                    if (0.5..1.8).contains(&at[1])
                        && a.holds(at, -sunk - 0.005)
                        && !a.holds(at, NARROWS)
                    {
                        plane.1[side] = true;
                    }
                    if !a.holds(at, plane.0) {
                        return;
                    }
                    let (mut lo, mut hi) = (plane.0, a.half);
                    for _ in 0..12 {
                        let mid = 0.5 * (lo + hi);
                        if a.holds(at, mid) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    plane.0 = hi;
                };
                (0..=6).for_each(|s| test(f64::from(s) / 6.));
                // Tall stones have no corner at the height of a hand.
                if (p[1] > 1.15) != (q[1] > 1.15) {
                    test((1.15 - p[1]) / (q[1] - p[1]));
                }
                if (p[0] > 0.) != (q[0] > 0.) {
                    test(p[0] / (p[0] - q[0]));
                }
            }
        });
        Self {
            planes,
            edges,
            clear,
            foot,
        }
    }
    /// How far the opening is narrowed up to a depth.
    fn off(&self, from: f64, to: f64) -> f64 {
        let at = |y: f64| ((y + AHEAD) / PLANE).max(0.) as usize;
        let list = self.planes.iter().take(at(to) + 1).skip(at(from));
        list.fold(0., |a, p| a.max(p.0))
    }
    /// How far a casing at this depth has to reach outwards from the outline
    /// until it touches the wall on all sides.
    fn reach(&self, from: f64, to: f64) -> f64 {
        let at = |y: f64| ((y + AHEAD) / PLANE).max(0.) as usize;
        let list = self.edges.iter().take(at(to)).skip(at(from) + 1);
        let least = list.map(|e| e.iter().fold(f64::MAX, |a, b| a.min(*b)));
        -least.fold(-WIDEST, f64::max)
    }
}

/// A door that hangs: where, and what it needs to swing.
struct Hung {
    gate: Gate,
    make: Make,
    /// Front of the closed leaves behind the face of the wall.
    front: f64,
}
impl Hung {
    /// Hinges with the way along the closed leaf.
    fn pins(&self) -> impl Iterator<Item = f64> {
        let left = self.make.left || self.make.double();
        let right = !self.make.left || self.make.double();
        [(left, 1.), (right, -1.)]
            .into_iter()
            .filter_map(|(is, way)| is.then_some(way))
    }
    /// Points over which the leaves pass, in the frame of the gate.
    fn path(&self, more: f64) -> Vec<[f64; 2]> {
        let m = &self.make;
        let angle = m.angle + more;
        let (pin, w) = (m.arch.half - LINING, m.leaf());
        let mut list = vec![];
        for way in self.pins() {
            let n = (angle / 7.).ceil() as usize;
            for i in 1..=n {
                let a = (angle * i as f64 / n as f64).to_radians();
                let (s, c) = libm::sincos(a);
                let k = (w / 0.12).ceil() as usize;
                list.extend((1..=k).map(|k_| {
                    let r = w * k_ as f64 / k as f64;
                    [way * (c * r - pin), self.front - s * r]
                }));
            }
        }
        list
    }
    /// The open leaves, from the hinge to the free edge.
    fn open(&self) -> impl Iterator<Item = [[f64; 2]; 2]> {
        let m = &self.make;
        let (pin, w) = (m.arch.half - LINING, m.leaf());
        let (s, c) = libm::sincos(m.angle.to_radians());
        let front = self.front;
        self.pins()
            .map(move |way| [[-way * pin, front], [way * (c * w - pin), front - s * w]])
    }
    /// Whether a point of the plan is inside a sector of its leaves.
    fn sweeps(&self, p: Vec3) -> bool {
        let m = &self.make;
        let q = self.gate.local(p);
        let (pin, w) = (m.arch.half - LINING, m.leaf() + 0.03);
        q.y < self.front + 0.05
            && self.pins().any(|way| {
                let x = way * q.x + pin;
                let y = self.front - q.y;
                libm::hypot(x, y) < w && libm::atan2(y, x).to_degrees() < m.angle + 3.
            })
    }
}

impl World {
    /// Triangles of everything near a place, in the world.
    fn around_gate(&self, at: Vec3, reach: f64, mut each: impl FnMut([Vec3; 3])) {
        self.nearby(at, reach, &mut each);
    }
}

/// What else counts at a gate.
struct Around<'a> {
    /// Doors that hang already.
    others: &'a [Hung],
    /// Whether people need this place for the stairs.
    stairs: &'a dyn Fn(Vec3) -> bool,
    /// Where the stairs begin.
    feet: Vec<Vec3>,
}

/// The best door for a gate, with the price of its place.
fn fit(world: &World, gate: &Gate, near: &Around<'_>) -> Option<(f64, Hung)> {
    if let Some(found) = shaped(world, gate, near) {
        return Some(found);
    }
    // A portal may narrow its hole in the wall. Its height counts between the
    // new sides only.
    let mut gate = gate.clone();
    let half = Free::new(world, &gate, SUNK).clear[0];
    if half >= gate.arch.half {
        return None;
    }
    let a = gate.arch;
    gate.arch = Arch {
        half,
        spring: a.spring + a.rise,
        rise: 0.,
        point: 0.,
    };
    let high = Free::new(world, &gate, SUNK).clear[1];
    gate.arch.spring = high.min(gate.arch.spring);
    shaped(world, &gate, near)
}
/// A door in an opening of this width, whose sides may lie farther back, or
/// whose upper corners may be cut.
fn shaped(world: &World, gate: &Gate, near: &Around<'_>) -> Option<(f64, Hung)> {
    let a = gate.arch;
    let round = [0.4, 0.6, 0.8, 1.].into_iter().filter_map(|rise| {
        let flat = a.rise <= 0. && a.spring - rise > 1.2;
        flat.then_some(Arch {
            spring: a.spring - rise,
            rise,
            ..a
        })
    });
    std::iter::once(a).chain(round).find_map(|arch| {
        let gate = Gate {
            arch,
            ..gate.clone()
        };
        [SUNK, 3. * SUNK, 6. * SUNK].into_iter().find_map(|sunk| {
            let free = Free::new(world, &gate, sunk);
            place(world, &gate, near, &free, sunk)
        })
    })
}
fn place(
    world: &World,
    gate: &Gate,
    near: &Around<'_>,
    free: &Free,
    sunk: f64,
) -> Option<(f64, Hung)> {
    let others = near.others;
    let wide = 2. * (gate.arch.half - LINING);
    let t = thick(&gate.style, if wide > 1.45 { 0.5 * wide } else { wide });
    let deep = t + 0.055;
    // The first place where the wall is on both sides of the casing.
    let held = |y: f64| {
        let i = ((y + AHEAD) / PLANE).round() as usize;
        let all = free.planes.get(i + 1..i + (deep / PLANE) as usize);
        all.is_some_and(|p| !p.is_empty() && p.iter().all(|p| p.1 == [true; 2]))
    };
    let steps = ((AHEAD + gate.deep - deep) / PLANE) as usize;
    let mut front = (0..steps)
        .map(|i| i as f64 * PLANE - AHEAD)
        .find(|y| held(*y))?;
    let slide = gate.style == "station" && pocket(world, gate, wide);
    if slide {
        front = 0.5 * (gate.deep - t);
    }
    let off = if slide {
        free.off(-0.05, front + deep)
    } else {
        free.off(-AHEAD, front + deep)
    };
    if off > NARROWS {
        return None;
    }
    let round = |v: f64| (v * 200. + 1e-6).floor() / 200.;
    let up = |v: f64| (v * 200. - 1e-6).ceil() / 200.;
    let off = off + 0.002;
    let a = &gate.arch;
    let arch = Arch {
        half: round(a.half - off),
        spring: round(a.spring - if a.rise > 0. { 0. } else { off }),
        rise: if a.rise > 0. {
            round(a.rise - off).max(0.01)
        } else {
            0.
        },
        point: a.point,
    };
    if arch.spring + arch.rise < LOW || arch.half < 0.35 {
        return None;
    }
    let mut make = Make {
        arch,
        low: ((free.foot + 0.01) * 200.).ceil() / 200.,
        cut: None,
        left: true,
        angle: 90.,
        slide,
        sunk: sunk.max(up(a.half - arch.half
            + free.reach(front, front + deep)
            + SUNK)),
        deep: if slide { gate.deep - front } else { deep },
    };
    // The crown of an arch before the leaves would stop them.
    let before = free
        .planes
        .iter()
        .position(|p| p.0 > 0. || p.1 != [false; 2]);
    let before = before.map_or(0., |i| front - (i as f64 * PLANE - AHEAD));
    if !slide && arch.rise > 0. && before > 0.06 {
        make.cut = Some(arch.spring - 0.02);
        if arch.spring < LOW + 0.05 {
            return None;
        }
    }
    let two = make.double();
    let top = arch.top(0., LINING);
    let boxes = world.solids(gate.at, a.half + 2. * make.leaf() + 1.);
    let z = [gate.at.z + make.low + 0.05, gate.at.z + top];
    let boxes: Vec<_> = boxes
        .into_iter()
        .filter(|(q, low)| *low < z[1] && q.top > z[0])
        // The wall itself, whose stones reach over an arch.
        .filter(|(q, _)| {
            !(-9..=9).any(|k| {
                let x = 0.1 * f64::from(k) * (arch.half - LINING);
                q.distance(gate.world([x, front + 0.5 * t])) == 0.
            })
        })
        .collect();
    let mut best: Option<(f64, Hung)> = None;
    for left in [true, false] {
        if two && !left {
            break;
        }
        for (k, angle) in [100., 90., 78.].into_iter().enumerate() {
            make.left = left;
            make.angle = angle;
            let hung = Hung {
                gate: gate.clone(),
                make,
                front,
            };
            let mut cost = k as f64;
            if !slide {
                let path = hung.path(0.);
                // It rests with some room behind it.
                let blocked = hung.path(2.).iter().any(|p| {
                    let [x, y] = gate.world(*p);
                    let p = Vec3::new(x, y, gate.at.z);
                    boxes.iter().any(|(q, _)| q.distance([x, y]) < 0.025)
                        || others
                            .iter()
                            .any(|o| (o.gate.at.z - gate.at.z).abs() < 2. && o.sweeps(p))
                });
                // Closed doors of others stand still, but in the way.
                let far = |o: &Hung| {
                    let m = &o.make;
                    let ends =
                        [-1., -0.5, 0., 0.5, 1.].map(|k| [k * (m.arch.half - LINING), o.front]);
                    (o.gate.at.z - gate.at.z).abs() < 2.
                        && ends.iter().any(|p| {
                            let [x, y] = o.gate.world(*p);
                            hung.sweeps(Vec3::new(x, y, gate.at.z))
                        })
                };
                if blocked || others.iter().any(far) {
                    continue;
                }
                // Rather the other side than a leaf before the steps, and
                // rather no door than one that rests there.
                let steps = |[x, y]: [f64; 2]| {
                    let [x, y] = gate.world([x, y]);
                    (near.stairs)(Vec3::new(x, y, gate.at.z))
                };
                let rests = hung.open().any(|[a, b]| {
                    [0.4, 0.7, 1.]
                        .iter()
                        .any(|k| steps([0, 1].map(|i| a[i] + k * (b[i] - a[i]))))
                });
                if rests {
                    continue;
                }
                let crowds = path.iter().any(|p| steps(*p));
                cost += if crowds { 4. } else { 0. };
                // A leaf that ends close before a flight or wall shuts the way
                // past it. Best that is not the way to the stairs.
                let shut = |([a, b], way): ([[f64; 2]; 2], f64)| {
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let long = libm::hypot(d[0], d[1]).max(0.01);
                    let ends = (1..=5).any(|i| {
                        let k = 0.1 * f64::from(i) / long;
                        let at = gate.world([b[0] + k * d[0], b[1] + k * d[1]]);
                        boxes.iter().any(|(q, _)| q.distance(at) < 0.02)
                    });
                    let behind = |p: &Vec3| {
                        let p = gate.local(*p);
                        p.y < front && -way * p.x > a[0].abs()
                    };
                    ends && near.feet.iter().any(behind)
                };
                let bars = hung.open().zip(hung.pins()).any(shut);
                cost += if bars { 6. } else { 0. };
                // An open leaf rests best along the wall of a corner.
                let way = if left { -1. } else { 1. };
                let room = (1..=10).find(|i| {
                    let [x, y] = gate.world([way * (a.half + 0.2 * f64::from(*i)), front - 0.6]);
                    boxes.iter().any(|(q, _)| q.distance([x, y]) < 0.02)
                });
                cost += 0.05 * f64::from(room.unwrap_or(11));
            }
            if best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, hung));
            }
            break;
        }
    }
    best
}
/// Whether the wall beside an opening is long enough to take both leaves.
fn pocket(world: &World, g: &Gate, wide: f64) -> bool {
    let boxes = world.solids(g.at, 2. * wide + 1.);
    let y = 0.5 * g.deep;
    [-1., 1.].iter().all(|side| {
        (1..=8).all(|i| {
            let x = side * (g.arch.half + 0.5 * wide * f64::from(i) / 8.);
            [0.6, 1.8].iter().all(|z| {
                let [x, y] = g.world([x, y]);
                let z = g.at.z + z;
                boxes
                    .iter()
                    .any(|(q, low)| *low < z && z < q.top && q.distance([x, y]) == 0.)
            })
        })
    })
}

fn door() -> &'static Thing {
    static DOOR: &str = "door";
    let all: &'static [Thing] = &THINGS;
    all.iter()
        .find(|t| t.name == DOOR)
        .expect("the catalog has a door")
}

/// The doors of one house, one after the other.
fn choose(world: &World, gates: &[Gate], floors: &BTreeMap<[String; 2], Floor>) -> Vec<Hung> {
    let mut hung: Vec<Hung> = vec![];
    let mut done = vec![false; gates.len()];
    for i in 0..gates.len() {
        if done[i] {
            continue;
        }
        let g = &gates[i];
        let mut sides = vec![g.clone()];
        for (j, o) in gates.iter().enumerate().skip(i + 1) {
            if !done[j] && g.meets(o) {
                done[j] = true;
                sides.push(o.clone());
            }
        }
        if g.outside {
            sides.push(g.behind());
        }
        let floors: Vec<_> = floors
            .iter()
            .filter(|(k, f)| k[0] == g.room[0] && (f.at.z - g.at.z).abs() < 1.)
            .map(|(_, f)| (f, libm::sincos(f.yaw.to_radians())))
            .collect();
        let stairs = |p: Vec3| {
            floors.iter().any(|(f, (s, c))| {
                let d = p - f.at;
                let [x, y] = [d.x * c + d.y * s, d.y * c - d.x * s];
                let lane = |r: &[f64; 4]| r[0] < x && x < r[1] && r[2] < y && y < r[3];
                f.lanes.iter().any(lane)
                    || f.feet.iter().any(|q| libm::hypot(q[0] - x, q[1] - y) < 0.7)
            })
        };
        let around = Around {
            others: &hung,
            stairs: &stairs,
            feet: (floors.iter())
                .flat_map(|(f, (s, c))| {
                    let place = move |q: &[f64; 2]| {
                        let more = [q[0] * c - q[1] * s, q[0] * s + q[1] * c];
                        f.at + Vec3::new(more[0], more[1], 0.)
                    };
                    f.feet.iter().map(place)
                })
                .collect(),
        };
        let most = sides.iter().fold(0_f64, |a, s| a.max(s.area));
        let best = sides
            .iter()
            .enumerate()
            .filter_map(|(k, s)| {
                let (cost, h) = fit(world, s, &around)?;
                // The first side of an entrance is the inside.
                let more = if g.outside {
                    5. * k as f64
                } else {
                    0.5 * (1. - s.area / most.max(1.))
                };
                Some((cost + more, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        hung.extend(best.map(|b| b.1));
    }
    hung
}

impl Area {
    /// Hang doors into all gates, and keep their swing free of furniture.
    pub(super) fn hang(&mut self, world: &World, wishes: &mut [Wish]) -> Result<()> {
        let gates = std::mem::take(&mut self.gates);
        // Houses stand apart, their doors do not meet.
        let mut houses: Vec<Vec<Gate>> = vec![];
        let mut known = HashMap::new();
        for g in gates {
            let n = houses.len();
            let i = *known.entry(g.room[0].clone()).or_insert(n);
            if i == n {
                houses.push(vec![]);
            }
            houses[i].push(g);
        }
        let floors = &self.dwellings;
        let hung = theo_geom::try_parts(
            houses.iter(),
            20_000 * houses.len(),
            |g| g.len(),
            |_, g| Ok::<_, Diagnostic>(choose(world, g, floors)),
        )?;
        let hung: Vec<Hung> = hung.into_iter().flatten().collect();
        let line = self.line;
        for h in &hung {
            self.line = h.gate.line;
            self.metric(|s| s.leaves(h)).map_err(|e| {
                if e.field("line").is_null() {
                    e.detail("line", h.gate.line)
                } else {
                    e
                }
            })?;
            for wish in wishes.iter_mut() {
                let f = &mut wish.floor;
                let d = f.at - h.gate.at;
                let reach = 0.5 * libm::hypot(f.size[0], f.size[1]) + 6.;
                if d.z.abs() > 1. || h.make.slide || libm::hypot(d.x, d.y) > reach {
                    continue;
                }
                let (s, c) = libm::sincos(f.yaw.to_radians());
                let mut r = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
                let inside = |p: [f64; 2]| {
                    let [x, y] = h.gate.world(p);
                    let (x, y) = (x - f.at.x, y - f.at.y);
                    [x * c + y * s, y * c - x * s]
                };
                for p in h.path(0.) {
                    let p = inside(p);
                    r = [
                        r[0].min(p[0]),
                        r[1].max(p[0]),
                        r[2].min(p[1]),
                        r[3].max(p[1]),
                    ];
                }
                let r = [r[0] - GRIP, r[1] + GRIP, r[2] - GRIP, r[3] + GRIP].map(neat);
                let [a, b] = [0.5 * f.size[0], 0.5 * f.size[1]];
                if r[0] < a && r[1] > -a && r[2] < b && r[3] > -b {
                    f.swings.push(r);
                    f.leaves
                        .extend(h.open().map(|l| l.map(|p| inside(p).map(neat))));
                }
            }
        }
        self.line = line;
        Ok(())
    }
    fn leaves(&mut self, h: &Hung) -> Result<()> {
        // Doors to the outside show the colour of their house.
        let sd = h.gate.room[0].bytes().fold(self.world_seed, |a, b| {
            a.wrapping_mul(0x0100_0193) ^ u32::from(b)
        });
        let mut rng = Rng(sd ^ 0xd00f);
        let pick = (rng.unit() * 3.) as usize;
        let variant = if h.gate.outside {
            1 + pick
        } else {
            4 * (pick % 2)
        };
        let style = &h.gate.style;
        let key = format!("{style} {variant} {:?}", h.make);
        let name = match self.hung.get(&key) {
            Some(name) => name.clone(),
            None => {
                let name = format!("ThDoor{}_{}", self.hung.len() + 1, style.replace(':', "_"));
                let own = self.chosen(style)?;
                self.wear(style, own, "put")?;
                let make = h.make;
                let done = self.formed(&name, door(), Some(style), "", variant, &|g| {
                    super::super::goods::doors::build(g, &make);
                });
                self.skin = None;
                done?;
                self.hung.insert(key, name.clone());
                name
            }
        };
        let [x, y] = h.gate.world([0., h.front]);
        let yaw = neat(h.gate.yaw.rem_euclid(360.));
        let put = format!("put {name} {} yaw={yaw}", show([x, y, h.gate.at.z]));
        if h.gate.ruin.is_empty() {
            return self.emit(&put);
        }
        self.emit(&h.gate.ruin)?;
        self.emit(&put)?;
        self.emit("crumble off")
    }
}
