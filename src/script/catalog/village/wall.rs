//! The wall around a place: its course, its gates and its towers.
use super::map::*;
use super::plan::Plan;

/// Room between the wall and houses, yards and streets.
const SPACE: f64 = 9.;
/// Half a gate with the towers beside it, and the tower of a corner.
const STRAIGHT: f64 = 14.5;
/// A corner this near to the towers of a gate needs none of its own.
const APART: f64 = 13.;
/// Two towers of a town wall need this distance.
const TOWERS: f64 = 7.4;

/// Where a road goes through.
pub(super) struct Gate {
    pub at: Flat,
    pub wide: f64,
}
pub(super) struct Wall {
    /// Corners, with the place to the left.
    pub line: Vec<Flat>,
    pub gates: Vec<Gate>,
    pub towers: Vec<Flat>,
}

/// Where two lines cross, as shares of both.
fn cross(a: [Flat; 2], b: [Flat; 2]) -> Option<[f64; 2]> {
    let (u, v, w) = (sub(a[1], a[0]), sub(b[1], b[0]), sub(b[0], a[0]));
    let area = dot(left(u), v);
    if area.abs() < 1e-9 {
        return None;
    }
    let s = -dot(left(v), w) / area;
    let t = -dot(left(u), w) / area;
    ((0. ..=1.).contains(&s) && (0. ..=1.).contains(&t)).then_some([s, t])
}

/// Everything the wall has to go around.
fn blocks(plan: &Plan) -> Vec<Block> {
    let mut all: Vec<Block> = vec![];
    for h in &plan.houses {
        all.extend(h.rooms.iter().chain(&h.yard).chain(&h.graves).copied());
    }
    all.extend(plan.market.iter().map(|m| m.block));
    all
}

pub(super) fn inside(line: &[Flat], p: Flat) -> bool {
    let mut odd = false;
    for (i, a) in line.iter().enumerate() {
        let b = line[(i + 1) % line.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

impl Wall {
    pub fn new(plan: &Plan, town: bool) -> Option<Self> {
        let ring = plan.ring(if town { SPACE } else { 6. });
        if ring.len() < 3 {
            return None;
        }
        let all = blocks(plan);
        if !town {
            return Some(Self {
                line: ring,
                gates: vec![],
                towers: vec![],
            });
        }
        let tight = tighten(ring.clone(), plan, &all);
        for mut line in [tight, ring] {
            let gates = gates(&mut line, plan);
            let clear = |b: &Block| {
                b.corners()
                    .iter()
                    .all(|p| inside(&line, *p) && off_ring(*p, &line) > 4.5)
            };
            if let Some(gates) = gates.filter(|_| all.iter().all(clear)) {
                let towers = towers(&line, &gates);
                return Some(Self {
                    line,
                    gates,
                    towers,
                });
            }
        }
        None
    }
}

fn off_ring(p: Flat, line: &[Flat]) -> f64 {
    let n = line.len();
    let all = (0..n).map(|i| off_line(p, line[i], line[(i + 1) % n]));
    all.fold(f64::INFINITY, f64::min)
}

/// Bends long sides inwards where nothing stands behind them, so that the
/// wall follows the houses and no empty meadow lies within.
fn tighten(mut line: Vec<Flat>, plan: &Plan, all: &[Block]) -> Vec<Flat> {
    let streets: Vec<_> = plan.streets.iter().filter(|s| !s.country).collect();
    let clear = |a: Flat, b: Flat| {
        let n = (far(a, b) / 2.).ceil().max(1.) as usize;
        (0..=n).all(|i| {
            let p = add(a, i as f64 / n as f64, sub(b, a));
            all.iter().all(|b| b.off(p) > SPACE - 2.)
                && streets
                    .iter()
                    .all(|s| off_lines(p, &s.line) > 0.5 * s.width + 5.)
        })
    };
    for _ in 0..5 {
        let n = line.len();
        let mut best: Option<(f64, usize, Flat)> = None;
        for i in 0..n {
            let (a, b) = (line[i], line[(i + 1) % n]);
            let long = far(a, b);
            if long < 46. {
                continue;
            }
            let inward = left(sub(b, a));
            for t in [0.3, 0.4, 0.5, 0.6, 0.7] {
                let side = long * f64::min(t, 1. - t);
                let mut deep = (0.8 * side).min(40.);
                while deep > 5. {
                    let p = add(add(a, t, sub(b, a)), deep / long, inward);
                    let gain = 0.5 * deep * long;
                    let more = best.is_none_or(|b| gain > b.0);
                    if side > 21. && more && clear(a, p) && clear(p, b) {
                        best = Some((gain, i, p));
                        break;
                    }
                    deep -= 2.5;
                }
            }
        }
        let Some((_, i, p)) = best else { break };
        line.insert(i + 1, p);
    }
    line
}

/// A gate for every road. Its side has to run straight far enough, so corners
/// that stand too near move out along it.
fn gates(line: &mut [Flat], plan: &Plan) -> Option<Vec<Gate>> {
    let n = line.len();
    for _ in 0..8 {
        let mut gates: Vec<(usize, Gate)> = vec![];
        let mut moved = false;
        for s in plan.streets.iter() {
            for w in s.line.windows(2) {
                for i in 0..n {
                    let (a, b) = (line[i], line[(i + 1) % n]);
                    let Some([t, _]) = cross([a, b], [w[0], w[1]]) else {
                        continue;
                    };
                    let long = far(a, b);
                    let dir = sub(b, a).map(|v| v / long);
                    let (s0, s1) = (t * long, (1. - t) * long);
                    if s0 < STRAIGHT {
                        line[i] = add(a, s0 - STRAIGHT - 0.1, dir);
                        moved = true;
                    }
                    if s1 < STRAIGHT {
                        line[(i + 1) % n] = add(b, STRAIGHT + 0.1 - s1, dir);
                        moved = true;
                    }
                    if moved {
                        break;
                    }
                    let d = sub(w[1], w[0]);
                    let sine = dot(left(dir), d).abs() / far(w[0], w[1]);
                    let wide = (3.4 / sine.max(0.5)).clamp(3.4, 5.);
                    let at = add(a, t, sub(b, a));
                    // A corner of the road may touch the side twice.
                    if gates.iter().all(|(_, g)| far(g.at, at) > 1.) {
                        gates.push((i, Gate { at, wide }));
                    }
                }
                if moved {
                    break;
                }
            }
            if moved {
                break;
            }
        }
        if !moved {
            let apart = (0..gates.len()).all(|i| {
                gates[..i]
                    .iter()
                    .all(|(_, g)| far(g.at, gates[i].1.at) > 22.)
            });
            let gates: Vec<_> = gates.into_iter().map(|g| g.1).collect();
            return (apart && !gates.is_empty()).then_some(gates);
        }
    }
    None
}

/// Two beside each gate and one at each corner that has room for it.
fn towers(line: &[Flat], gates: &[Gate]) -> Vec<Flat> {
    let mut all: Vec<Flat> = vec![];
    for g in gates {
        let n = line.len();
        let side = |i: &usize| off_line(g.at, line[*i], line[(*i + 1) % n]);
        let i = (0..n)
            .min_by(|a, b| side(a).total_cmp(&side(b)))
            .unwrap_or(0);
        let (a, b) = (line[i], line[(i + 1) % n]);
        let reach = (0.5 * g.wide + 4.1) / far(a, b);
        all.extend([-reach, reach].map(|k| add(g.at, k, sub(b, a))));
    }
    let beside = all.len();
    for p in line {
        let room = |(i, t): (usize, &Flat)| far(*t, *p) > if i < beside { APART } else { TOWERS };
        if all.iter().enumerate().all(room) {
            all.push(*p);
        }
    }
    all
}
