//! Discrete, deterministic search. Only the current accepted point can be
//! the parent of a trial. Rejected samples may teach the local slopes, never
//! supply a model, cache, or edit base.
use super::{
    edit::Position,
    job::{Goal, Job},
    measurement::{Metric, Reading},
};
use std::collections::BTreeSet;

pub struct Point {
    pub p: Position,
    pub reading: Reading,
}
pub struct History {
    pub points: Vec<Point>,
    pub best: usize,
    tried: BTreeSet<Position>,
}
impl History {
    pub fn new(initial: Point) -> Self {
        let tried = BTreeSet::from([initial.p.clone()]);
        Self {
            points: vec![initial],
            best: 0,
            tried,
        }
    }
    pub fn record(&mut self, point: Point, keep: bool) {
        if keep {
            self.best = self.points.len();
        }
        self.tried.insert(point.p.clone());
        self.points.push(point);
    }
    pub fn base(&self) -> &Point {
        &self.points[self.best]
    }
    pub fn stalled(&self) -> usize {
        self.points.len() - 1 - self.best
    }
    pub fn active(&self, job: &Job) -> Vec<usize> {
        let obs = &self.base().reading;
        let mut active = vec![];
        for (i, g) in job.goals.iter().enumerate() {
            if !obs.valid() || g.residual(obs.values[i]) != 0. {
                for &j in &g.via {
                    if !active.contains(&j) {
                        active.push(j);
                    }
                }
            }
        }
        if !obs.valid() {
            // Before the first valid model we may have to fix a different
            // part from the one requested. Respect explicit permissions.
            if job.goals.iter().any(|g| g.spec.via.is_none()) {
                for j in 0..job.knobs.len() {
                    if !active.contains(&j) {
                        active.push(j);
                    }
                }
            }
            active.sort_by_key(|j| !obs.suspects.contains(j));
        }
        active
    }
    fn axis(&self, j: usize) -> Vec<&Point> {
        let base = &self.base().p;
        let mut line = self
            .points
            .iter()
            .filter(|s| {
                s.p[j] != base[j]
                    && s.p
                        .iter()
                        .zip(base)
                        .enumerate()
                        .all(|(i, (a, b))| i == j || a == b)
            })
            .collect::<Vec<_>>();
        line.sort_by_key(|s| s.p[j].abs_diff(base[j]));
        line
    }
}

pub struct Decision {
    pub keep: bool,
    pub reason: &'static str,
    pub blocked: Vec<usize>,
}
impl Decision {
    /// Strict Pareto descent. Zero is protected exactly, no hidden tolerance
    /// and no weighted sum capable of buying a regression on another goal.
    pub fn compare(job: &Job, old: &Reading, new: &Reading) -> Self {
        let simple = |keep, reason| Self {
            keep,
            reason,
            blocked: vec![],
        };
        if !new.valid() {
            return simple(false, "invalid");
        }
        if !old.valid() {
            return simple(true, "recovered");
        }
        let mut blocked = vec![];
        let mut better = false;
        for (i, g) in job.goals.iter().enumerate() {
            let a = g.residual(old.values[i]).abs();
            let b = g.residual(new.values[i]).abs();
            if b > a {
                blocked.push(i);
            }
            better |= b < a;
        }
        if !blocked.is_empty() {
            return Self {
                keep: false,
                reason: "regression",
                blocked,
            };
        }
        if better {
            simple(true, "improved")
        } else {
            simple(false, "unchanged")
        }
    }
}

pub struct Proposal {
    pub p: Position,
    pub kind: &'static str,
    pub cost: usize,
}
struct Search<'a> {
    job: &'a Job,
    history: &'a History,
    base: &'a Point,
    axes: Vec<usize>,
    left: usize,
}

fn rounded(ideal: f64, last: u32) -> u32 {
    ideal.round().clamp(0., f64::from(last)) as u32
}

impl Search<'_> {
    fn proposal(&self, p: Position, kind: &'static str) -> Option<Proposal> {
        let cost = p.iter().zip(&self.base.p).filter(|(a, b)| a != b).count();
        if cost == 0 || cost > self.left || self.history.tried.contains(&p) {
            return None;
        }
        Some(Proposal { p, kind, cost })
    }
    fn single(&self, j: usize, ideal: f64, kind: &'static str) -> Option<Proposal> {
        if !ideal.is_finite() {
            return None;
        }
        let mut p = self.base.p.clone();
        p[j] = rounded(ideal, self.job.knobs[j].last);
        self.proposal(p, kind)
    }
    fn direct(&self, i: usize, g: &Goal, j: usize) -> Option<Proposal> {
        if !g.via.contains(&j) {
            return None;
        }
        let k = &self.job.knobs[j];
        let value = self.base.reading.values[i];
        if g.residual(value) == 0. {
            return None;
        }
        let current = f64::from(self.base.p[j]);
        let delta = g.aim(value) - value;
        let step = k.metres_per_tick();
        let ideal = if g.metric.length() {
            current + delta / step
        } else if let Some(name) = g.spec.view.as_ref() {
            let view = &self.job.views[name];
            let pixel = view.height.0 / f64::from(view.size[1]);
            if matches!(g.metric, Metric::Width | Metric::Height) {
                current + delta * pixel / step
            } else if let Some([x, y, w, h]) = g.spec.rect {
                // Hypothesize a translation in the fixed camera plane.
                // This is a proposal only. The actual visibility decides.
                let a = 0.5 * (f64::from(2 * x + w) - f64::from(view.size[0])) * pixel;
                let b = 0.5 * (f64::from(view.size[1]) - f64::from(2 * y + h)) * pixel;
                let [u, v, z] = view.target.map(|n| n.0);
                let guesses = match name.as_str() {
                    "front" => [u + a, z + b],
                    "back" => [u - a, z + b],
                    "left" => [v - a, z + b],
                    "right" => [v + a, z + b],
                    "top" => [u + a, v + b],
                    "bottom" => [u - a, v + b],
                    _ => return None,
                };
                let mut guesses = guesses;
                let orient = match name.as_str() {
                    "front" | "back" => [0, 2],
                    "left" | "right" => [1, 2],
                    _ => [0, 1],
                };
                if self
                    .job
                    .flow
                    .hints
                    .get(g.spec.part.as_deref())
                    .is_some_and(|s| {
                        s.center[orient[0]].d[j] == 0. && s.center[orient[1]].d[j] != 0.
                    })
                {
                    guesses.swap(0, 1);
                }
                return guesses.into_iter().find_map(|x| {
                    self.single(j, (x - k.value(0) * (step / k.step())) / step, "frame")
                });
            } else {
                return None;
            }
        } else if matches!(
            g.metric,
            Metric::Parts | Metric::Genus | Metric::Components | Metric::Cavities
        ) {
            current + delta / k.step()
        } else {
            return None;
        };
        self.single(j, ideal, "estimate")
    }

    /// Predict simple dimensions from the source once. Work in physical
    /// units, then round the proposal to the editable integer lattice.
    fn predict(&self) -> Option<Proposal> {
        use Metric::*;
        let mut slopes = vec![];
        let mut targets = vec![];
        let hints = &self.job.flow.hints;
        for (g, &x) in self.job.goals.iter().zip(&self.base.reading.values) {
            if g.via.is_empty() {
                continue;
            }
            let shape = hints.get(g.spec.part.as_deref())?;
            let delta = if g.residual(x) == 0. {
                0.
            } else {
                g.aim(x) - x
            };
            let mut row = vec![];
            for &j in &self.axes {
                let k = &self.job.knobs[j];
                let center = |i: usize| shape.center[i].d[j];
                let size = |i: usize| shape.size[i].d[j];
                let a = match g.metric {
                    Size(i) => size(i),
                    Center(i) => center(i),
                    Min(i) => center(i) - size(i) * 0.5,
                    Max(i) => center(i) + size(i) * 0.5,
                    Gap(i) | Offset(i) => {
                        let b = hints.get(g.spec.other.as_deref())?;
                        let shift = b.center[i].d[j] - center(i);
                        if matches!(g.metric, Gap(_)) {
                            shift - (size(i) + b.size[i].d[j]) * 0.5
                        } else {
                            shift
                        }
                    }
                    Width | Height => {
                        let name = g.spec.view.as_ref()?;
                        let view = &self.job.views[name];
                        let (u, v) = match name.as_str() {
                            "front" | "back" => (0, 2),
                            "left" | "right" => (1, 2),
                            "top" | "bottom" => (0, 1),
                            _ => return None,
                        };
                        let scale = f64::from(view.size[1]) / view.height.0;
                        scale * size(if matches!(g.metric, Width) { u } else { v })
                    }
                    Area | Volume
                        if self.axes.len() == 1 && x > 0. && delta != 0. && g.aim(x) > 0. =>
                    {
                        let power = match (g.metric, shape.power(j)?) {
                            (Area, 3) => 2,
                            (Volume, n) => n,
                            _ => return None,
                        };
                        let value = k.value(self.base.p[j]);
                        let want = value * (g.aim(x) / x).powf(1. / power as f64);
                        return self.single(j, (want - k.value(0)) / k.step(), "scale");
                    }
                    _ => return None,
                };
                let slope = a * k.metres_per_tick();
                if !slope.is_finite() {
                    return None;
                }
                row.push(slope);
            }
            if row.iter().any(|&v| v != 0.) {
                slopes.push(row);
                targets.push(delta);
            } else if delta != 0. {
                return None;
            }
        }
        let used = (0..self.axes.len())
            .filter(|&j| slopes.iter().any(|r| r[j] != 0.))
            .count();
        if used == 0 || slopes.len() < used {
            return None;
        }
        let d = if slopes.len() == 1 {
            slopes[0]
                .iter()
                .map(|&v| if v == 0. { 0. } else { targets[0] / v })
                .collect()
        } else {
            least_squares(&slopes, &targets)?
        };
        let mut p = self.base.p.clone();
        for (&j, dx) in self.axes.iter().zip(d) {
            if !dx.is_finite() {
                return None;
            }
            p[j] = rounded(f64::from(p[j]) + dx, self.job.knobs[j].last);
        }
        self.proposal(p, "dimensions")
    }

    fn extrapolate(&self, lines: &[Vec<&Point>]) -> Option<Proposal> {
        let values = &self.base.reading.values;
        let mut slopes = vec![vec![0.; self.axes.len()]; values.len()];
        for (c, &j) in self.axes.iter().enumerate() {
            for (i, &old) in values.iter().enumerate() {
                if let Some(s) = lines[c]
                    .iter()
                    .find(|p| p.reading.valid() && p.reading.values[i] != old)
                {
                    let dx = f64::from(s.p[j]) - f64::from(self.base.p[j]);
                    slopes[i][c] = (s.reading.values[i] - old) / dx;
                }
            }
        }
        // Simultaneously compensate dependent dimensions (for example
        // width and position when the centre must stay fixed).
        if self.left >= 2 && self.axes.len() >= 2 {
            let target = self
                .job
                .goals
                .iter()
                .zip(values)
                .map(|(g, &x)| {
                    if g.residual(x) == 0. {
                        0.
                    } else {
                        g.aim(x) - x
                    }
                })
                .collect::<Vec<_>>();
            if let Some(delta) = least_squares(&slopes, &target) {
                let mut p = self.base.p.clone();
                for (&j, d) in self.axes.iter().zip(delta) {
                    p[j] = rounded(f64::from(p[j]) + d, self.job.knobs[j].last);
                }
                if let Some(q) = self.proposal(p, "coupled") {
                    return Some(q);
                }
            }
        }
        for (i, g) in self.job.goals.iter().enumerate() {
            let old = values[i];
            if g.residual(old) == 0. {
                continue;
            }
            for (c, &j) in self.axes.iter().enumerate() {
                let slope = slopes[i][c];
                if !g.via.contains(&j) || slope == 0. {
                    continue;
                }
                let at = f64::from(self.base.p[j]) + (g.aim(old) - old) / slope;
                if let Some(q) = self.single(j, at, "secant") {
                    return Some(q);
                }
            }
        }
        None
    }

    fn probe(&self, j: usize, line: &[&Point], pass: usize) -> Option<Proposal> {
        let last = self.job.knobs[j].last;
        let start = self.base.p[j];
        let step = (last / 8).max(1);
        let x = match pass {
            0 if !self.base.reading.valid() => last.div_ceil(2),
            0 => start.saturating_add(step).min(last),
            1 => start.saturating_sub(step),
            2 => last,
            3 => 0,
            4 => start.saturating_add(1).min(last),
            5 => start.saturating_sub(1),
            _ => {
                // Split the largest unsampled interval. No loop over the
                // potentially million ticks, only over real observations.
                let mut ticks = vec![start, 0, last];
                ticks.extend(line.iter().map(|p| p.p[j]));
                ticks.sort_unstable();
                let pair = ticks.windows(2).max_by_key(|p| p[1] - p[0])?;
                if pair[1] - pair[0] < 2 {
                    return None;
                }
                pair[0] + (pair[1] - pair[0]) / 2
            }
        };
        self.single(j, f64::from(x), "probe")
    }

    fn next(&self) -> Option<Proposal> {
        let lines = self
            .axes
            .iter()
            .map(|&j| self.history.axis(j))
            .collect::<Vec<_>>();
        if self.base.reading.valid() {
            if self.history.points.len() == 1 {
                if let Some(q) = self.predict() {
                    return Some(q);
                }
            }
            if self.history.stalled() != 0 && self.axes.len() > 1 {
                // A failed adjustment along one axis is information. Sample
                // unobserved directions before extrapolating a coupled move.
                for (i, g) in self.job.goals.iter().enumerate() {
                    for (&j, line) in self.axes.iter().zip(&lines) {
                        if line.is_empty() {
                            if let Some(q) = self.direct(i, g, j) {
                                return Some(q);
                            }
                        }
                    }
                }
            }
            if let Some(q) = self.extrapolate(&lines) {
                return Some(q);
            }
            for (i, g) in self.job.goals.iter().enumerate() {
                for &j in &self.axes {
                    if let Some(q) = self.direct(i, g, j) {
                        return Some(q);
                    }
                }
            }
        }
        if !self.base.reading.valid() && self.axes.len() > 1 {
            // A rejected probe may expose the next independent failure.
            // Charge and validate the entire proposed combination from the
            // original accepted point. Do not copy any failed mesh or cache.
            for old in self.history.points.iter().skip(1).rev() {
                if old.reading.suspects == self.base.reading.suspects {
                    continue;
                }
                for &j in &old.reading.suspects {
                    if !self.axes.contains(&j) || old.p[j] != self.base.p[j] {
                        continue;
                    }
                    let last = self.job.knobs[j].last;
                    for x in [last.div_ceil(2), last, 0] {
                        let mut p = old.p.clone();
                        p[j] = x;
                        if let Some(q) = self.proposal(p, "repair") {
                            return Some(q);
                        }
                    }
                }
            }
            for (c, &j) in self.axes.iter().enumerate() {
                // Prefer a single, localized repair over resetting every
                // permitted parameter when the design is initially invalid.
                for pass in [0, 2, 3] {
                    if let Some(q) = self.probe(j, &lines[c], pass) {
                        return Some(q);
                    }
                }
            }
            let mut p = self.base.p.clone();
            for &j in &self.axes {
                if self.base.reading.suspects.is_empty() || self.base.reading.suspects.contains(&j)
                {
                    p[j] = self.job.knobs[j].last.div_ceil(2);
                }
            }
            if let Some(q) = self.proposal(p, "interior") {
                return Some(q);
            }
        }
        for pass in 0..=6 {
            for (c, &j) in self.axes.iter().enumerate() {
                if let Some(q) = self.probe(j, &lines[c], pass) {
                    return Some(q);
                }
            }
        }
        // Small integer constraints can have no improving single-axis step.
        if self.left >= 2 {
            for (c, &j) in self.axes.iter().enumerate() {
                for &k in &self.axes[c + 1..] {
                    for [dx, dy] in [[1, 1], [-1, -1], [1, -1], [-1, 1]] {
                        let mut p = self.base.p.clone();
                        for (a, d) in [(j, dx), (k, dy)] {
                            p[a] = p[a].saturating_add_signed(d).min(self.job.knobs[a].last);
                        }
                        if let Some(q) = self.proposal(p, "pair") {
                            return Some(q);
                        }
                    }
                }
            }
        }
        None
    }
}

pub fn next(job: &Job, history: &History, axes: Vec<usize>, left: usize) -> Option<Proposal> {
    Search {
        job,
        history,
        axes,
        base: history.base(),
        left,
    }
    .next()
}

/// A small, row-normalized local estimate in grid units. The ridge makes
/// unobserved directions zero. Reject non-finite solutions. The estimator
/// cannot approve a candidate, even if its predicted error is exactly zero.
fn least_squares(rows: &[Vec<f64>], targets: &[f64]) -> Option<Vec<f64>> {
    let n = rows.first()?.len();
    let mut system = vec![vec![0.; n + 1]; n];
    let mut useful = 0;
    for (row, &y) in rows.iter().zip(targets) {
        let size = row.iter().copied().fold(0., f64::hypot);
        if size == 0. || !size.is_finite() {
            continue;
        }
        useful += 1;
        for i in 0..n {
            let a = row[i] / size;
            for (j, &b) in row.iter().enumerate() {
                system[i][j] += a * (b / size);
            }
            system[i][n] += a * (y / size);
        }
    }
    if useful < 2 {
        return None;
    }
    for (i, row) in system.iter_mut().enumerate() {
        row[i] += 1e-10;
    }
    for k in 0..n {
        let pivot = (k..n).max_by(|&a, &b| system[a][k].abs().total_cmp(&system[b][k].abs()))?;
        system.swap(k, pivot);
        let scale = system[k][k];
        if scale.abs() < 1e-14 {
            return None;
        }
        for a in &mut system[k][k..] {
            *a /= scale;
        }
        let row = system[k].clone();
        for (i, r) in system.iter_mut().enumerate() {
            if i == k {
                continue;
            }
            let f = r[k];
            for j in k..=n {
                r[j] -= f * row[j];
            }
        }
    }
    let out = system.into_iter().map(|r| r[n]).collect::<Vec<_>>();
    out.iter().all(|d| d.is_finite()).then_some(out)
}
