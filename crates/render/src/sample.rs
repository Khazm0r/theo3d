//! Fixed film strata, then low discrepancy paths with per-pixel shifts.
//! No shared RNG and no ordering dependency between threads.

#[inline]
pub(crate) fn mix(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}

#[inline]
pub(crate) fn uniform(v: u32) -> f64 {
    (mix(v) as f64 + 0.5) * (1. / 4294967296.)
}

fn radical(mut n: u32, base: u32) -> f64 {
    let inv = 1.0 / base as f64;
    let mut weight = inv;
    let mut r = 0.;
    while n != 0 {
        r += weight * (n % base) as f64;
        n /= base;
        weight *= inv;
    }
    r
}

pub(crate) fn film(i: u32, n: u32) -> [f64; 2] {
    match n {
        1 => [0.5, 0.5],
        2 => [[0.25, 0.25], [0.75, 0.75]][i as usize],
        4 => [
            [0.125, 0.375],
            [0.625, 0.125],
            [0.375, 0.875],
            [0.875, 0.625],
        ][i as usize],
        _ => {
            // A Latin hypercube on square sample counts. The remaining
            // counts use bit reversal with a half-cell offset.
            let k = (n as f64).sqrt() as u32;
            let x = (i as f64 + 0.5) / n as f64;
            let y = if k * k == n {
                let row = i / k;
                let col = i % k;
                ((col * k + (k - 1 - row)) as f64 + 0.5) / n as f64
            } else {
                let (mut rank, mut remaining, mut j) = (0, n, i);
                while remaining > 1 {
                    let even = remaining.div_ceil(2);
                    if j % 2 == 1 {
                        rank += even;
                        remaining -= even;
                    } else {
                        remaining = even;
                    }
                    j /= 2;
                }
                (rank as f64 + 0.5) / n as f64
            };
            [x, y]
        }
    }
}

const DIMENSIONS: [u32; 32] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131,
];

/// Keep the default sequence stable for existing looks. Both backends
/// receive the same precomputed film offsets and path table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sampling {
    #[default]
    Halton,
    Stratified,
}

/// One visit per stratum, in every dimension. Small sample counts may cover
/// only a fraction of a high-base radical inverse. Select permutations whose
/// neighbouring dimensions also cover pairs of coordinates evenly (disks,
/// light sources and scattering lobes all consume adjacent dimensions).
fn stratify(paths: &mut [[f64; DIMENSIONS.len()]], film: &[[f64; 2]]) {
    let n = paths.len();
    let mut previous: Vec<usize> = (0..n).collect();
    let mut older = previous.clone();
    previous.sort_unstable_by_key(|&i| (film[i][1] * n as f64) as usize);
    let mut trial = older.clone();
    let mut winner = older.clone();
    let mut serial = 0u32;
    // Use toroidal distances so the per-pixel shifts preserve the score.
    // Only the nearest eight neighbours in the earlier coordinate matter.
    let penalty = |order: &[usize], ranks: &[usize]| {
        let mut cost = 0u64;
        for (i, &p) in order.iter().enumerate() {
            for dx in 1..=(n / 2).min(8) {
                let delta = ranks[p].abs_diff(ranks[order[(i + dx) % n]]);
                let dy = delta.min(n - delta);
                let d2 = (dx * dx + dy * dy) as u64;
                cost += (1u64 << 32) / (d2 * d2);
            }
        }
        cost
    };
    for d in 0..DIMENSIONS.len() {
        let mut best = u64::MAX;
        for _ in 0..16 {
            for i in (1..n).rev() {
                serial += 1;
                let k = (u64::from(mix(serial)) * (i + 1) as u64) >> 32;
                trial.swap(i, k as usize);
            }
            let cost = 4 * penalty(&previous, &trial) + penalty(&older, &trial);
            if cost < best {
                best = cost;
                winner.copy_from_slice(&trial);
            }
        }
        std::mem::swap(&mut older, &mut previous);
        for (i, (path, &rank)) in paths.iter_mut().zip(&winner).enumerate() {
            path[d] = (rank as f64 + 0.5) / n as f64;
            previous[rank] = i;
        }
    }
}

pub(crate) struct Samples {
    film: Vec<[f64; 2]>,
    pub(crate) paths: Vec<[f64; DIMENSIONS.len()]>,
    seed: u32,
}

impl Samples {
    pub fn for_look(look: &crate::Look) -> Self {
        let n = look.sample_count();
        let mut seq = Self::new(n, look.seed);
        if look.sampling == Sampling::Stratified && n > 1 && look.pass == crate::Pass::Beauty {
            stratify(&mut seq.paths, &seq.film);
        }
        seq
    }
    pub fn new(count: u32, seed: u32) -> Self {
        Self {
            film: (0..count).map(|i| film(i, count)).collect(),
            paths: (0..count)
                .map(|i| DIMENSIONS.map(|b| radical(i + 1, b)))
                .collect(),
            seed,
        }
    }
    #[inline]
    pub fn offsets(&self) -> &[[f64; 2]] {
        &self.film
    }
    #[inline]
    pub fn stream(&self, pixel: u32, index: usize) -> Stream<'_> {
        Stream {
            shift: mix(pixel ^ mix(self.seed)),
            point: &self.paths[index],
            dimension: 0,
        }
    }
}

pub(crate) struct Stream<'a> {
    shift: u32,
    point: &'a [f64; DIMENSIONS.len()],
    dimension: u32,
}
impl Stream<'_> {
    /// A separately shifted copy of the same low-discrepancy point.
    pub fn fork(&self, branch: u32) -> Self {
        Self {
            shift: mix(self.shift ^ branch.wrapping_mul(0x5bd1e995)),
            point: self.point,
            dimension: 0,
        }
    }
    #[inline]
    pub fn next(&mut self) -> f64 {
        let d = self.dimension;
        self.dimension += 1;
        let s = self.shift.wrapping_add(d.wrapping_mul(0x9e3779b9));
        let v = self.point[d as usize % DIMENSIONS.len()] + uniform(s);
        if v >= 1. { v - 1. } else { v }
    }
    #[inline]
    pub fn pair(&mut self) -> [f64; 2] {
        [self.next(), self.next()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_strata_stay_inside_pixel() {
        for n in 1..=512 {
            for i in 0..n {
                for value in film(i, n) {
                    assert!(value > 0. && value < 1., "{i}/{n}: {value}");
                }
            }
        }
        for n in [1, 2, 4, 9, 16, 64, 256] {
            for axis in 0..2 {
                let mean = (0..n).map(|i| film(i, n)[axis]).sum::<f64>() / n as f64;
                assert!((mean - 0.5).abs() < 1e-14);
            }
        }
    }
    #[test]
    fn short_paths_cover_every_dimension_and_leave_the_film_alone() {
        for n in [2, 3, 4, 7, 8, 12, 16, 24, 31, 32, 64, 100, 255, 512] {
            let look = crate::Look {
                samples: n,
                sampling: Sampling::Stratified,
                ..Default::default()
            };
            let seq = Samples::for_look(&look);
            assert_eq!(seq.film, Samples::new(n, 0).film);
            for d in 0..DIMENSIONS.len() {
                let mut ranks: Vec<_> =
                    seq.paths.iter().map(|p| (p[d] * n as f64) as u32).collect();
                ranks.sort_unstable();
                assert!(ranks.iter().copied().eq(0..n));
            }
        }
    }

    #[test]
    fn sampler_is_repeatable_and_has_local_state() {
        let samples = Samples::new(32, 23);
        let sequence = |p| {
            let mut r = samples.stream(p, 9);
            (0..70).map(|_| r.pair()).collect::<Vec<_>>()
        };
        assert_eq!(sequence(11), sequence(11));
        assert_ne!(sequence(0), sequence(1));
        assert!(sequence(17).iter().flatten().all(|v| (0.0..1.).contains(v)));
    }
}
