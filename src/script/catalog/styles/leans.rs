//! Sloping and round roofs beside a higher room. The side towards its wall
//! goes on from the ridge up to that wall, so that no trough stays between.
use super::openings::Span;
use super::*;

/// One side of a bay of a roof that goes on to a higher wall.
pub(super) struct Lean {
    /// 1 for the right side, -1 for the left one.
    pub side: f64,
    /// Heights at the ridge and at the wall.
    pub z: [f64; 2],
    /// Where the bay begins and ends, over an end wall below a higher room.
    pub y: [f64; 2],
    /// Its first and last face are seen.
    pub open: [bool; 2],
}
impl Lean {
    /// Whether it lies above this place of its bay.
    pub fn covers(&self, side: f64, y: [f64; 2]) -> bool {
        self.side == side && self.y[0] <= y[0] + 1e-6 && y[1] - 1e-6 <= self.y[1]
    }
}

/// What such a side leans on: the height at the wall, and from where to where
/// the wall stands beside the bay.
type Rest = Option<(f64, [f64; 2])>;

impl Kit<'_> {
    /// The higher walls to the left and to the right of the bay `i` of a roof
    /// with its ridge at `ridge`.
    fn rests(&self, i: usize, ridge: f64) -> [Rest; 2] {
        if self.place.passage || !matches!(self.roof, "pitched" | "vault") {
            return [None; 2];
        }
        let out = self.half[0] + self.thick;
        let start = i as f64 * self.bay;
        [3, 1].map(|side| {
            let near = self.place.near[side].iter().filter_map(|&([a, b], wall)| {
                // The right wall counts from its far end.
                let [a, b] = if side == 1 {
                    [b, a].map(|v| 2. * self.half[1] - v)
                } else {
                    [a, b]
                };
                let z = (ridge + 0.05 * out).min(wall - 0.3);
                let y = [(a - start).max(0.), (b - start).min(self.bay)];
                let high = z > self.top + 0.4 * (ridge - self.top);
                (high && y[1] - y[0] > 0.3).then_some((z, y))
            });
            near.max_by(|a, b| (a.1[1] - a.1[0]).total_cmp(&(b.1[1] - b.1[0])))
        })
    }
    /// Whether any part of this roof goes on to a higher wall.
    pub(super) fn leans_anywhere(&self, ridge: f64) -> bool {
        (0..self.bays).any(|i| self.rests(i, ridge).iter().any(Option::is_some))
    }
    /// Height at both walls at one end of the hall, left and right.
    pub(super) fn leans_at(&self, far: bool, ridge: f64) -> [Option<f64>; 2] {
        let i = if far { self.bays - 1 } else { 0 };
        self.rests(i, ridge).map(|r| {
            let (z, y) = r?;
            let gap = if far { self.bay - y[1] } else { y[0] };
            (gap < 0.05).then_some(z)
        })
    }
    /// Where the roof of a bay begins and ends. Below a higher room it covers
    /// the end wall as well.
    pub(super) fn over_ends(&self, s: &Span) -> [f64; 2] {
        let more = [0, 1].map(|k| {
            let blunt = s.around.ends[k] == super::openings::Edge::Blunt;
            if blunt && s.reach[k].is_finite() {
                s.reach[k].min(self.thick)
            } else {
                0.
            }
        });
        [-more[0], s.length + more[1]]
    }
    /// The sides of this bay that go on to a higher wall.
    pub(super) fn leans(&self, s: &Span, ridge: f64) -> Vec<Lean> {
        let i = (s.at[0] / self.bay).round() as usize;
        let mine = self.rests(i, ridge);
        let before = i.checked_sub(1).map(|i| self.rests(i, ridge));
        let after = (i + 1 < self.bays).then(|| self.rests(i + 1, ridge));
        let ends = self.over_ends(s);
        let mut list = vec![];
        for (k, rest) in mine.into_iter().enumerate() {
            let Some((z, [a, b])) = rest else {
                continue;
            };
            let side = |o: Option<[Rest; 2]>| o.and_then(|o| o[k]).filter(|o| o.0 == z);
            let first = a < 0.05;
            let last = b > self.bay - 0.05;
            let goes_on = [
                first && side(before).is_some_and(|o| o.1[1] > self.bay - 0.05),
                last && side(after).is_some_and(|o| o.1[0] < 0.05),
            ];
            list.push(Lean {
                side: k as f64 * 2. - 1.,
                z: [ridge, z],
                y: [
                    if first { ends[0] } else { a },
                    if last { ends[1] } else { b },
                ],
                open: goes_on.map(|on| !on),
            });
        }
        list
    }
    /// The body of a lean-to over the points `under`, from the ridge to the
    /// wall: its deck, the faces at both ends and the wall at the side.
    pub(super) fn lean_body(
        &self,
        [body, deck]: [&str; 2],
        o: &Lean,
        under: &[[f64; 2]],
    ) -> String {
        let out = self.half[0] + self.thick;
        let [y0, y1] = o.y;
        let top = |x: f64| o.z[0] + (o.z[1] - o.z[0]) * x / out;
        let face = |mat: &str, line: Vec<[f64; 2]>, y: [f64; 2]| {
            let line: Vec<_> = line.into_iter().map(|[a, z]| [o.side * a, z]).collect();
            plate(mat, &line, y)
        };
        let far = out - 0.005;
        let sheet = vec![
            [0., top(0.) - 0.1],
            [far, top(far) - 0.1],
            [far, top(far)],
            [0., top(0.)],
        ];
        let mut t = face(deck, sheet, o.y);
        let foot = under.last().map_or(self.top, |p| p[1]);
        let wall = vec![
            [far - 0.2, foot],
            [far, foot],
            [far, top(far) - 0.09],
            [far - 0.2, top(far - 0.2) - 0.09],
        ];
        t += &face(body, wall, o.y);
        for (open, y) in o.open.into_iter().zip([[y0, y0 + 0.2], [y1 - 0.2, y1]]) {
            for p in under.windows(2).filter(|_| open) {
                let [[a, b], [c, d]] = [p[0], p[1]];
                let c = c.min(far - 0.19);
                let [e, f] = [a, c].map(|x| top(x) - 0.09);
                if c - a < 0.01 || f - d < 0.01 {
                    continue;
                }
                let mut line = vec![[a, b.min(e - 0.005)], [c, d], [c, f], [a, e]];
                if e - b < 0.01 {
                    line = vec![[a, e - 0.005], [c, d], [c, f]];
                }
                t += &face(body, line, y);
            }
        }
        t
    }
}
