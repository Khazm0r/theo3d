//! Courses of stones and what is left of them in a ruin.
use super::masonry::Arch;
use super::*;

/// One stone of a face between two lines of courses.
#[derive(Clone, Debug)]
pub(super) struct Cell {
    pub x: [f64; 2],
    /// Lines below and above.
    pub k: [usize; 2],
    pub id: usize,
    pub there: bool,
    /// Broken out of the face while the core still holds what lies above.
    pub socket: bool,
}
/// How the stones of a kind of wall lie.
#[derive(Clone, Copy)]
pub(super) struct Bond {
    pub course: f64,
    /// Shortest and longest stone.
    pub long: [f64; 2],
    pub joint: f64,
    /// Share of a stone that its corners lose.
    pub cut: f64,
    /// Depth of the rounded edge and how far faces differ.
    pub round: f64,
    pub relief: f64,
    /// Waves of the courses, slanting joints and stones over two courses.
    pub wild: f64,
    pub jump: f64,
}
pub(super) const FIELD: Bond = Bond {
    course: 0.21,
    long: [0.2, 0.52],
    joint: 0.016,
    cut: 0.3,
    round: 0.05,
    relief: 0.03,
    wild: 0.03,
    jump: 0.17,
};
pub(super) const ASHLAR: Bond = Bond {
    course: 0.3,
    long: [0.42, 0.85],
    joint: 0.007,
    cut: 0.03,
    round: 0.014,
    relief: 0.006,
    wild: 0.,
    jump: 0.,
};
pub(super) const TOWN: Bond = Bond {
    course: 0.4,
    long: [0.5, 1.05],
    joint: 0.014,
    cut: 0.09,
    round: 0.03,
    relief: 0.022,
    wild: 0.008,
    jump: 0.05,
};
/// Blocks at the corners and ends of walls.
pub(super) const QUOIN: f64 = 0.32;

pub(super) struct Lay {
    pub bond: Bond,
    /// Heights of the lines between the courses.
    pub lines: Vec<f64>,
    pub cells: Vec<Cell>,
    /// An opening below some of the stones and whether its arch stands.
    pub arch: Option<(Arch, bool)>,
    long: f64,
    join: [bool; 2],
    seed: u32,
}
impl Lay {
    /// Lines are the same in all pieces of a wall, stones differ.
    pub fn lines(bond: &Bond, low: f64, high: f64, most: usize) -> Vec<f64> {
        let n = ((high - low) / bond.course).round().clamp(1., most as f64) as usize;
        let mut rng = Rng(seed("courses", n as u32));
        let uneven = if bond.wild > 0. { 0.22 } else { 0.06 };
        let parts: Vec<_> = (0..n).map(|_| 1. + uneven * rng.between(-1., 1.)).collect();
        let k = (high - low) / parts.iter().sum::<f64>();
        let mut z = low;
        let mut all = vec![low];
        for p in &parts[..n - 1] {
            z += k * p;
            all.push(z);
        }
        all.push(high);
        all
    }
    /// `from` is the first course with stones.
    pub fn new(k: &Work<'_>, bond: Bond, lines: Vec<f64>, from: usize, side: &str) -> Self {
        let mut rng = k.rng(side, 0);
        let mut cells: Vec<Cell> = vec![];
        let n = lines.len() - 1;
        let mut taken: Vec<Vec<[f64; 2]>> = vec![vec![]; n + 1];
        let reach = 0.5 * bond.long[0];
        for c in from..n {
            // Stones of this course cross the end of the piece.
            let tooth = |end: bool| {
                let far = reach * (0.55 + 0.45 * hash(77, c as i64, n as i64));
                if end && c % 2 == 0 {
                    far
                } else if end {
                    -far
                } else {
                    0.
                }
            };
            let [a, b] = [tooth(k.join[0]), k.long + tooth(k.join[1])];
            let mut free = vec![[a, b]];
            for [p, q] in taken[c].clone() {
                let split = free
                    .iter()
                    .flat_map(|[a, b]| [[*a, b.min(p)], [a.max(q), *b]]);
                free = split.filter(|[a, b]| b - a > 1e-6).collect();
            }
            let below: Vec<f64> = cells
                .iter()
                .filter(|s| s.k[1] == c)
                .flat_map(|s| s.x)
                .collect();
            for [from, to] in free {
                let mut x = from;
                while to - x > 1e-6 {
                    let mut long = rng.between(bond.long[0], bond.long[1]);
                    // No joint above another one.
                    if below
                        .iter()
                        .any(|j| (j - x - long).abs() < 0.22 * bond.long[0])
                    {
                        long += 0.4 * bond.long[0];
                    }
                    if to - x - long < 0.8 * bond.long[0] {
                        long = if to - x > 1.5 * bond.long[1] {
                            0.5 * (to - x)
                        } else {
                            to - x
                        };
                    }
                    let end = x + long;
                    let tall = rng.unit() < bond.jump
                        && c + 1 < n
                        && long < 0.75 * bond.long[1]
                        && x > 0.3
                        && end < k.long - 0.3;
                    if tall {
                        taken[c + 1].push([x, end]);
                    }
                    cells.push(Cell {
                        x: [x, end],
                        k: [c, c + 1 + usize::from(tall)],
                        id: cells.len(),
                        there: true,
                        socket: false,
                    });
                    x = end;
                }
            }
        }
        Self {
            bond,
            lines,
            cells,
            arch: None,
            long: k.long,
            join: k.join,
            seed: k.seed,
        }
    }
    /// Keep the parts of all stones that `free` leaves at the middle height.
    pub fn clip(&mut self, free: impl Fn([f64; 2], f64) -> Vec<[f64; 2]>) {
        let mut cells = vec![];
        for c in &self.cells {
            let z = 0.5 * (self.lines[c.k[0]] + self.lines[c.k[1]]);
            for x in free(c.x, z) {
                if x[1] - x[0] > 0.05 {
                    cells.push(Cell { x, ..c.clone() });
                }
            }
        }
        self.cells = cells;
    }
    /// Take out what a ruin has lost. A stone needs others below more than
    /// half of it. `high` is the height of the whole wall.
    pub fn fall(&mut self, k: &Work<'_>, high: f64) {
        if k.decay.ruin <= 0. {
            return;
        }
        self.cells.sort_by_key(|c| (c.k[0], c.id));
        for i in 0..self.cells.len() {
            let c = &self.cells[i];
            let mut rng = k.rng("fall", c.id);
            let mid = 0.5 * (c.x[0] + c.x[1]);
            let q = self.lines[c.k[1]] / high + rng.between(-0.045, 0.05);
            let (one, two) = (rng.unit(), rng.unit());
            let first = c.k[0] == 0 || self.lines[c.k[0]] < 0.;
            let below = self.lines[c.k[0]] - 0.04;
            let held = steps(c.x[0], c.x[1], 15)
                .into_iter()
                .filter(|x| {
                    let stone =
                        |o: &Cell| o.there && o.k[1] == c.k[0] && o.x[0] <= *x && *x <= o.x[1];
                    // Beyond the teeth of a joint lies the next piece.
                    let own = |o: &Cell| o.k[1] == c.k[0] && o.x[0] <= *x && *x <= o.x[1];
                    let right = 2. * *x > self.long;
                    let far = if right { self.long - *x } else { *x };
                    let next = self.join[usize::from(right)]
                        && far < 0.7 * self.bond.long[0]
                        && !self.cells[..i].iter().any(own)
                        && k.loss(*x) <= 1. - self.lines[c.k[0]] / high;
                    next || self.cells[..i].iter().any(stone)
                        || (self.arch).is_some_and(|(a, ok)| ok && a.over(*x, below))
                })
                .count();
            let there = k.loss(mid) <= 1. - q.min(0.995) && (first || held >= 9);
            let socket = !first && one < 0.07 && k.decay.ruin > 0.12 + 0.85 * two;
            let c = &mut self.cells[i];
            (c.there, c.socket) = (there, socket);
        }
    }
    /// Height up to which stones lie on each other without a gap.
    pub fn sky(&self, x: f64) -> f64 {
        // Stones of the neighbours fill the teeth at both ends.
        let tooth = 0.51 * self.bond.long[0];
        let x = x.clamp(
            if self.join[0] { tooth } else { 0. },
            self.long - if self.join[1] { tooth } else { 0. },
        );
        let above = match self.arch {
            Some((a, ok)) if a.over(x, a.spring) => {
                if !ok {
                    return self.lines[0];
                }
                a.spring + 0.05
            }
            _ => f64::NEG_INFINITY,
        };
        // The lowest stone that has fallen takes all above it along.
        let lost = self
            .cells
            .iter()
            .filter(|c| !c.there && c.x[0] <= x && x <= c.x[1] && self.lines[c.k[1]] > above);
        let line = lost.map(|c| c.k[0]).min();
        self.lines[line.unwrap_or(self.lines.len() - 1)]
    }
    /// Height of a line, with a slow wave that ends at the joints of pieces.
    fn line(&self, i: usize, x: f64) -> f64 {
        let calm = (x.min(self.long - x) / 0.5).clamp(0., 1.);
        let last = i == 0 || i + 1 == self.lines.len();
        let turn = f64::from(self.seed % 97);
        let wave = libm::sin(2.9 * x + turn + 2.3 * i as f64)
            + libm::sin(1.7 * i as f64 + 3. * turn - 5.3 * x);
        self.lines[i]
            + if last {
                0.
            } else {
                self.bond.wild * calm * wave
            }
    }
    /// Corners of a stone in X and Z, a joint smaller than its place.
    pub fn quad(&self, c: &Cell) -> [[f64; 2]; 4] {
        let slant = |x: f64| {
            let calm = (x.min(self.long - x) / 0.3).clamp(0., 1.);
            let turn = hash(self.seed, c.k[0] as i64, (x * 1000.).round() as i64) - 0.5;
            1.6 * self.bond.wild * calm * turn
        };
        let g = 0.5 * self.bond.joint;
        let [a, b] = c.x;
        let (s, t) = (slant(a), slant(b));
        let [low, up] = c.k;
        [
            [a - s + g, self.line(low, a) + g],
            [b - t - g, self.line(low, b) + g],
            [b + t - g, self.line(up, b) - g],
            [a + s + g, self.line(up, a) - g],
        ]
    }
}

impl Builder<'_> {
    /// A stone from `back` to its face at `front`, both along Y.
    pub(super) fn dress(
        &mut self,
        k: &Work<'_>,
        mat: &str,
        bond: &Bond,
        quad: [[f64; 2]; 4],
        [back, front]: [f64; 2],
        rng: &mut Rng,
    ) -> Result<()> {
        let mid = [0, 1].map(|i| 0.25 * quad.iter().map(|p| p[i]).sum::<f64>());
        let side = (quad[1][0] - quad[0][0]).min(quad[3][1] - quad[0][1]);
        let out = (front - back).signum();
        let front = front + out * bond.relief * rng.between(-1., 1.);
        let cuts: [f64; 4] = std::array::from_fn(|_| bond.cut * rng.between(0.35, 1.25));
        // The face of a stone leans a little.
        let lean = [0, 1].map(|_| 0.6 * bond.relief * rng.between(-1., 1.));
        if side < 0.02 {
            return Ok(());
        }
        if k.coarse > 0 {
            let ring = |y: f64| quad.iter().map(|p| k.at(p[0], y, p[1])).collect();
            return self.prism(mat, vec![ring(back), ring(front)]);
        }
        let mut line = vec![];
        for i in 0..4 {
            let (p, b) = (quad[i], quad[(i + 1) % 4]);
            let a = quad[(i + 3) % 4];
            let near = |q: [f64; 2]| {
                let long = (q[0] - p[0]).hypot(q[1] - p[1]);
                let t = (cuts[i] * side / long).min(0.42);
                [0, 1].map(|j| p[j] + (q[j] - p[j]) * t)
            };
            line.extend([near(a), near(b)]);
        }
        let round = bond.round.min(0.24 * side);
        let half = [
            0.5 * (quad[1][0] - quad[0][0]),
            0.5 * (quad[3][1] - quad[0][1]),
        ];
        let ring = |y: f64, inset: f64, lean: [f64; 2]| {
            line.iter()
                .map(|p| {
                    let d = [0, 1].map(|j| p[j] - mid[j]);
                    let q = [0, 1].map(|j| mid[j] + d[j] * (1. - inset / half[j]).max(0.3));
                    let y = y + lean[0] * d[0] / half[0] + lean[1] * d[1] / half[1];
                    k.at(q[0], y, q[1])
                })
                .collect::<Vec<_>>()
        };
        self.prism(
            mat,
            vec![
                ring(back, 0., [0.; 2]),
                ring(front - out * round, 0., lean),
                ring(front, 0.85 * round, lean),
            ],
        )
    }
}
