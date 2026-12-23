//! Parts of the outside that several styles share: tiled slopes, the ridge
//! and steps before an entrance.
use super::openings::Span;
use super::*;

/// A point of a roof: along the eaves, away from the ridge, above the slope.
pub(super) type Slope<'a> = &'a dyn Fn(f64, f64, f64) -> [f64; 3];

/// The same parts further along X.
pub(super) fn slide(text: &str, x: f64) -> String {
    if x == 0. {
        return text.to_owned();
    }
    let mut out = String::new();
    for line in text.lines() {
        let words = line.split_ascii_whitespace().enumerate().map(|(i, w)| {
            // Only the points move, not the sizes behind them.
            let point = i == 2
                || i > 2 && (line.starts_with("  loft") || i == 3 && line.starts_with("  beam"));
            if !point {
                return w.to_owned();
            }
            let ring = w.split('|').map(|p| {
                let (a, rest) = p.split_once(',').unwrap_or((p, ""));
                format!("{},{rest}", neat(a.parse::<f64>().unwrap_or(0.) + x))
            });
            ring.collect::<Vec<_>>().join("|")
        });
        out += &format!("  {}\n", words.collect::<Vec<_>>().join(" "));
    }
    out
}

impl Kit<'_> {
    /// Tiles on one slope between `d` metres from the ridge, with a row of
    /// raised ones across them. `u` runs along the eaves.
    pub(super) fn tiles(&self, mat: &str, at: Slope, u: [f64; 2], d: [f64; 2], out: f64) -> String {
        let l = u[1] - u[0];
        if self.q == Quality::Blockout {
            let ring = |d: f64| {
                [(0, -0.06), (0, 0.05), (1, 0.05), (1, -0.06)]
                    .map(|(i, h)| at(u[i], d, h))
                    .to_vec()
            };
            return loft(mat, &[ring(d[0]), ring(d[1])]);
        }
        // Rows count from the ridge, so that all parts of a roof meet.
        let step = (0.07 * out).clamp(0.4, 1.);
        let lip = 0.09 * step;
        let ring = |d: f64, h: f64| {
            vec![
                at(u[0], d, -0.06),
                at(u[0], d, h),
                at(u[1], d, h),
                at(u[1], d, -0.06),
            ]
        };
        let high = |d: f64| lip * (d / step).fract();
        let mut rings = vec![ring(d[0], high(d[0] + 1e-6))];
        let mut k = ((d[0] + 0.06) / step).floor() + 1.;
        while k * step < d[1] - 0.06 {
            rings.extend([ring(k * step, lip), ring(k * step + 0.004 + 1e-3 * l, 0.)]);
            k += 1.;
        }
        rings.push(ring(d[1], high(d[1] - 1e-6)));
        let mut s = loft(mat, &rings);
        let n = (l / step).round().max(1.);
        let w = 0.17 * step;
        for i in 0..n as usize {
            let x = u[0] + (i as f64 + 0.5) * l / n;
            let ring = |d: f64| {
                [
                    (-w, -0.02),
                    (-0.75 * w, 0.8 * w),
                    (0., 1.2 * w),
                    (0.75 * w, 0.8 * w),
                    (w, -0.02),
                ]
                .map(|(a, h)| at(x + a, d, h))
                .to_vec()
            };
            s += &loft(mat, &[ring(d[0]), ring(d[1])]);
        }
        s
    }
    /// Round tiles over the ridge.
    pub(super) fn ridge(&self, mat: &str, [x, z]: [f64; 2], y: [f64; 2]) -> String {
        let w = (0.02 * self.half[0]).clamp(0.11, 0.3);
        let line = [
            [-w, -0.05],
            [w, -0.05],
            [w, 0.4 * w],
            [0.6 * w, w],
            [-0.6 * w, w],
            [-w, 0.4 * w],
        ];
        plate(mat, &line.map(|[a, b]| [x + a, z + b + 0.02]), y)
    }
    /// Steps from a raised floor to the ground between two low walls. `half` is
    /// half their width, they start `from` metres before the wall.
    pub(super) fn flight(
        &mut self,
        s: &Span,
        [mid, half, from]: [f64; 3],
        [base, side]: [&str; 2],
        solid: &mut String,
    ) {
        let lift = s.around.lift;
        if lift < 0.08 {
            return;
        }
        let n = (lift / 0.17).ceil();
        // Few steps need more length, or their ramp gets too steep to walk.
        let run = ((n - 1.).max(1.) * 0.33).max(1.25 * (lift + 0.12));
        let (rise, tread) = (lift / n, run / (n - 1.).max(1.));
        let x = s.length - mid;
        for i in 0..n as usize {
            // The last step ends level with the sill, or a foot catches there.
            let last = i + 1 == n as usize;
            let z = if last {
                0.02
            } else {
                (i + 1) as f64 * rise - lift
            };
            let y = i as f64 * tread - run - from;
            self.steps += &block(
                base,
                [x - half, y, -lift - 0.1],
                [x + half, -from + 0.01, z],
            );
        }
        for k in [-1., 1.] {
            let a = [half, half + 0.45].map(|v| mid + k * v);
            let [a, b] = [a[0].min(a[1]), a[0].max(a[1])];
            *solid += &block(
                side,
                [a, from - 0.05, -lift - 0.2],
                [b, from + run + 0.1, -0.06],
            );
            *solid += &block(
                side,
                [a - 0.05, from - 0.05, -0.062],
                [b + 0.05, from + run + 0.15, 0.06],
            );
        }
    }
}
