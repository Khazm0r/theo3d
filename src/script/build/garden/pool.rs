//! Meshes of a body of water: `pool` is the water itself, `bed` its ground
//! and shore, `cascade` the falling sheets of a river, `reeds` its plants.
use super::*;
use crate::generate::basin::{Basin, Kind, Plan, Spot, Station, noise};

/// `lake W,D`, `sea W,D`, `canal W,D` or `river x,y,width x,y,width ...`.
pub(in super::super::super) fn parse(w: &mut Words<'_>, seed: u32, water: &str) -> Result<Basin> {
    let unit = w.unit;
    let kind = match w.next("lake, river, sea or canal")? {
        "lake" => Kind::Lake,
        "river" => Kind::River,
        "sea" => Kind::Sea,
        "canal" => Kind::Canal,
        _ => return Err(error("use lake, river, sea or canal")),
    };
    let mut course = vec![];
    let mut size = [0.; 2];
    if kind == Kind::River {
        while w.has() {
            course.push(unit.list(w.next("x,y,width")?)?);
        }
    } else {
        size = unit.list(w.next("width,depth")?)?;
    }
    Ok(Basin {
        kind,
        at: [0.; 3],
        yaw: 0.,
        size,
        course,
        falls: w.whole("falls", 0, 8)?,
        step: w.len("step", 1.1)?,
        depth: w.size_len("depth", 1.)?,
        bank: w.size_len("bank", 1.)?,
        drop: w.len("drop", 0.15)?,
        rough: w.limited("rough", 0.5, 0., 1.)?,
        waves: w.len("waves", 0.)?,
        speed: w.limited("speed", 0.2, 0., 20.)?,
        raised: w.len("raised", 0.)?,
        seed,
        fine: 0.,
        even: w.flag("even")?,
        grade: match w.pop("grade") {
            Some(s) => (s.split(',').map(|z| unit.len(z))).collect::<Result<_>>()?,
            None => vec![],
        },
        water: water.to_owned(),
    })
}

/// Rows of positions with the place in the water of each.
type Row = Vec<([f64; 2], Spot)>;
type Grid = Vec<Row>;

/// Offsets from one bank to the other, closer together at the shore.
fn across(half: f64, over: f64, n: usize) -> Vec<f64> {
    let mut one: Vec<f64> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            half * (1. - (1. - t) * (1. - t))
        })
        .collect();
    one.extend([0.24, 0.42, 0.62, 0.8, 1.].map(|t| half + over * t));
    let mut all: Vec<f64> = one.iter().skip(1).rev().map(|v| -v).collect();
    all.extend(one);
    all
}
fn between(a: &Station, b: &Station, t: f64) -> Station {
    let mix = |x: f64, y: f64| x + (y - x) * t;
    Station {
        at: [mix(a.at[0], b.at[0]), mix(a.at[1], b.at[1])],
        dir: [mix(a.dir[0], b.dir[0]), mix(a.dir[1], b.dir[1])],
        half: mix(a.half, b.half),
        shift: mix(a.shift, b.shift),
        level: a.level,
        run: mix(a.run, b.run),
    }
}
/// Station `run` metres along a river.
pub(crate) fn station(plan: &Plan, run: f64) -> Station {
    let all = &plan.stations;
    let i = all
        .partition_point(|s| s.run <= run)
        .clamp(1, all.len() - 1);
    let (a, b) = (&all[i - 1], &all[i]);
    let t = ((run - a.run) / (b.run - a.run).max(1e-9)).clamp(0., 1.);
    let mut s = between(a, b, t);
    s.level = plan.level(run);
    s
}
/// An offset that stays before the centre of a bend.
fn squeeze(o: f64, bend: [f64; 2]) -> f64 {
    let radius = 1. / bend[usize::from(o < 0.)].max(1e-6);
    let over = o.abs() - 0.7 * radius;
    if over > 0. {
        let more = 0.2 * over / (over + 0.2 * radius);
        (radius * (0.7 + more)).copysign(o)
    } else {
        o
    }
}
/// Sharpest turn to the left and to the right nearby.
fn bends(plan: &Plan, s: &Station, over: f64) -> [f64; 2] {
    let mut bend = [0_f64; 2];
    for w in plan.stations.windows(2) {
        if (w[0].run - s.run).abs() < 1.5 * s.half + over {
            let turn = turn(w[0].dir, w[1].dir) / (w[1].run - w[0].run).max(1e-6);
            bend[usize::from(turn < 0.)] = bend[usize::from(turn < 0.)].max(turn.abs());
        }
    }
    bend
}
/// A place `o` metres beside the middle of a river.
pub(super) fn beside(plan: &Plan, s: &Station, o: f64) -> [f64; 2] {
    let o = squeeze(o + s.shift, bends(plan, s, 0.)) - s.shift;
    [s.at[0] - s.dir[1] * o, s.at[1] + s.dir[0] * o]
}
fn row(plan: &Plan, s: &Station, bend: [f64; 2], offsets: &[f64]) -> Vec<([f64; 2], Spot)> {
    let fall = plan
        .lips
        .iter()
        .map(|l| s.run - l)
        .min_by(|x, y| x.abs().total_cmp(&y.abs()))
        .unwrap_or(f64::INFINITY);
    offsets
        .iter()
        .map(|&o| {
            // Rows meet at the centre of a bend. Squeeze the inner bank
            // before it folds over.
            let bank = plan.river_bank(s.run, o > 0.);
            let over = (o.abs() - s.half).max(0.);
            // The line between wet and dry wanders, both ends stay.
            let t = (over / (1.42 * plan.basin.bank)).min(1.);
            let wave = noise(
                s.run / 1.7,
                5.5,
                plan.basin.seed ^ if o > 0. { 0x19 } else { 0x91 },
            );
            let wide = bank / plan.basin.bank * (1. + 0.7 * plan.basin.rough * wave * (1. - t));
            let o = o + (over * (wide - 1.)).copysign(o);
            let o = squeeze(o + s.shift, bend) - s.shift;
            let p = [s.at[0] - s.dir[1] * o, s.at[1] + s.dir[0] * o];
            let spot = Spot {
                inside: s.half - o.abs(),
                level: s.level,
                ramp: plan.ramp(s.run, s.half - o.abs()),
                bank,
                flow: s.dir,
                fall,
            };
            (p, spot)
        })
        .collect()
}
fn turn(a: [f64; 2], b: [f64; 2]) -> f64 {
    libm::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])
}
/// Pieces of a river that never turn far enough to meet themselves.
fn pieces(grid: &Grid) -> Vec<&[Row]> {
    let mut all = vec![];
    let (mut from, mut sum) = (0, 0.);
    for i in 1..grid.len() {
        sum += turn(grid[i - 1][0].1.flow, grid[i][0].1.flow).abs();
        if sum > 1.4 && i > from && i + 1 < grid.len() {
            all.push(&grid[from..=i]);
            (from, sum) = (i, 0.);
        }
    }
    all.push(&grid[from..]);
    all
}
/// Rows of a river from `from` to `to` metres. A fall adds its two edges.
fn reach(plan: &Plan, from: f64, to: f64, over: f64, n: usize, faces: bool) -> Grid {
    let mut stops: Vec<f64> = plan
        .stations
        .iter()
        .map(|s| s.run)
        .filter(|r| *r > from + 0.05 && *r < to - 0.05)
        .collect();
    if faces {
        stops.retain(|r| {
            let near = |l: &f64| (-0.7..1.9).contains(&(r - l));
            !plan.lips.iter().any(near)
        });
        stops.extend(plan.lips.iter().flat_map(|l| {
            // Close rows carry the slopes beside a fall.
            [-0.5, -0.001, 0.22, 0.42, 0.62, 0.85, 1.2, 1.7].map(|d| l + d)
        }));
        stops.retain(|r| *r >= from && *r <= to);
    }
    stops.extend([from, to]);
    stops.sort_by(f64::total_cmp);
    stops
        .iter()
        .map(|&r| {
            let s = station(plan, r);
            let bend = bends(plan, &s, over);
            row(plan, &s, bend, &across(s.half, over, n))
        })
        .collect()
}

impl Builder<'_> {
    /// A closed solid between a surface and points straight below it. The
    /// rows of a round one are rings, `cap` closes the innermost.
    pub(super) fn slab(
        &mut self,
        mat: &str,
        rows: &[Vec<[Vec3; 2]>],
        round: bool,
        cap: bool,
    ) -> Result<()> {
        let (n, m) = (rows.len(), rows[0].len());
        let count = n * m;
        let mut points: Vec<[f64; 3]> = Vec::with_capacity(2 * count);
        for side in 0..2 {
            points.extend(rows.iter().flatten().map(|p| point(p[side])));
        }
        let at = |i: usize, j: usize, low: bool| (i * m + j % m + usize::from(low) * count) as u32;
        let mut faces: Vec<[u32; 3]> = vec![];
        let mut quad = |a, b, c, d| faces.extend([[a, b, c], [a, c, d]]);
        let last = if round { m } else { m - 1 };
        for i in 0..n - 1 {
            for j in 0..last {
                quad(
                    at(i, j, false),
                    at(i + 1, j, false),
                    at(i + 1, j + 1, false),
                    at(i, j + 1, false),
                );
                quad(
                    at(i, j, true),
                    at(i, j + 1, true),
                    at(i + 1, j + 1, true),
                    at(i + 1, j, true),
                );
            }
            if !round {
                quad(
                    at(i, 0, false),
                    at(i, 0, true),
                    at(i + 1, 0, true),
                    at(i + 1, 0, false),
                );
                let e = m - 1;
                quad(
                    at(i, e, false),
                    at(i + 1, e, false),
                    at(i + 1, e, true),
                    at(i, e, true),
                );
            }
        }
        for j in 0..last {
            let e = n - 1;
            if !cap {
                quad(
                    at(0, j, false),
                    at(0, j + 1, false),
                    at(0, j + 1, true),
                    at(0, j, true),
                );
            }
            quad(
                at(e, j, false),
                at(e, j, true),
                at(e, j + 1, true),
                at(e, j + 1, false),
            );
        }
        if cap {
            for side in 0..2 {
                let mid = rows[0].iter().map(|p| p[side]).sum::<Vec3>() / m as f64;
                let c = points.len() as u32;
                points.push(point(mid));
                for j in 0..m {
                    let [a, b] = [at(0, j, side == 1), at(0, j + 1, side == 1)];
                    faces.push(if side == 0 { [c, a, b] } else { [c, b, a] });
                }
            }
        }
        self.solid(
            mat,
            json!({"mesh":{"vertices":points,"triangles":faces}}),
            O,
        )
    }

    pub(super) fn pool(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let cells = w.n("cells", 16, 64)?;
        let plan = parse(w, self.rng.0, mat)?.plan()?;
        let edge = (0.4 * plan.basin.bank).min(0.8);
        // Rows run ahead and columns to the left, or outwards and
        // counterclockwise. Both show their upper side.
        let grids: Vec<(Grid, bool)> = match plan.basin.kind {
            Kind::Lake => {
                let n = (4 * cells).clamp(24, 144);
                let rings = (cells / 2).clamp(5, 18);
                vec![(rings_of(&plan, n, &inner(rings), &[0.5 * edge, edge]), true)]
            }
            Kind::Canal => {
                let [x, y] = plan.basin.size.map(|v| 0.5 * v + 0.04);
                let n = (cells / 2).max(2);
                let line = |half: f64| (0..=n).map(move |i| half * (2. * i as f64 / n as f64 - 1.));
                let grid = line(y).map(|b| line(-x).map(|a| ([a, b], plan.spot([a, b]))).collect());
                vec![(grid.collect(), false)]
            }
            Kind::Sea => vec![(coast(&plan, cells, 3.), false)],
            Kind::River => {
                let end = plan.stations.last().map_or(0., |s| s.run);
                let mut starts = vec![0.];
                starts.extend(plan.lips.iter().map(|l| l + 0.12));
                let mut ends: Vec<f64> = plan.lips.iter().map(|l| l + 0.04).collect();
                ends.push(end);
                starts
                    .iter()
                    .zip(&ends)
                    .map(|(a, b)| (reach(&plan, *a, *b, edge, (cells / 4).max(2), false), false))
                    .collect()
            }
        };
        let end = plan.stations.last().map_or(0., |s| s.run);
        for (part, (grid, round)) in grids.into_iter().enumerate() {
            // The level belongs to the whole reach, also right at a lip.
            let stepped = plan.basin.kind == Kind::River && plan.basin.grade.is_empty();
            let level = stepped.then(|| {
                let from = part.checked_sub(1).map_or(0., |i| plan.lips[i]);
                let to = plan.lips.get(part).copied().unwrap_or(end);
                Plan::height(&plan.lips, plan.basin.step, 0.5 * (from + to))
            });
            let parts = if plan.basin.kind == Kind::River {
                pieces(&grid)
            } else {
                vec![grid.as_slice()]
            };
            for piece in parts {
                let rows: Vec<Vec<[Vec3; 2]>> = piece
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|&(p, mut s)| {
                                s.level = level.unwrap_or(s.level);
                                let mut top = plan.surface(p, s);
                                if plan.basin.kind == Kind::River {
                                    top +=
                                        0.012 * noise(p[0] * 2.3, p[1] * 2.3, plan.basin.seed ^ 5);
                                }
                                let low = (plan.bed(p, s) - 0.2).min(top - 0.06);
                                [v(p[0], p[1], top), v(p[0], p[1], low)]
                            })
                            .collect()
                    })
                    .collect();
                self.slab(mat, &rows, round, round)?;
            }
        }
        Ok(())
    }

    pub(super) fn bed(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let cells = w.n("cells", 16, 64)?;
        let plan = parse(w, self.rng.0, "")?.plan()?;
        let mut mats = mat.split('/');
        let dry = mats.next().unwrap_or(mat);
        let wet = mats.next().unwrap_or(dry);
        let bank = 1.42 * plan.basin.bank;
        let lay = |p: [f64; 2], s: Spot| {
            let top = plan.bed(p, s);
            [v(p[0], p[1], top), v(p[0], p[1], top - 0.25)]
        };
        match plan.basin.kind {
            Kind::Canal => Err(error("a canal has walls of boxes instead of a bed")),
            Kind::Lake => {
                let n = (5 * cells).clamp(32, 192);
                let line = 0.2 * plan.basin.bank;
                let rings = inner((cells / 2).clamp(6, 20));
                let grid = rings_of(&plan, n, &rings, &[0.5 * line, line]);
                let rows: Vec<Vec<_>> = grid
                    .iter()
                    .map(|r| r.iter().map(|&(p, s)| lay(p, s)).collect())
                    .collect();
                self.slab(wet, &rows, true, true)?;
                let out: Vec<_> = [0.24, 0.32, 0.44, 0.6, 0.75, 0.88, 1.]
                    .iter()
                    .map(|t| if *t < 0.3 { line } else { bank * t })
                    .collect();
                let grid = rings_of(&plan, n, &[], &out);
                let rows: Vec<Vec<_>> = grid
                    .iter()
                    .map(|r| r.iter().map(|&(p, s)| lay(p, s)).collect())
                    .collect();
                self.slab(dry, &rows, true, false)
            }
            Kind::Sea => {
                let grid = coast(&plan, cells / 2 + 1, bank);
                let split = grid
                    .iter()
                    .position(|r| r[0].1.inside > -2.2)
                    .unwrap_or(1)
                    .max(1);
                for (m, rows) in [(dry, &grid[..=split]), (wet, &grid[split..])] {
                    let rows: Vec<Vec<_>> = rows
                        .iter()
                        .map(|r| r.iter().map(|&(p, s)| lay(p, s)).collect())
                        .collect();
                    self.slab(m, &rows, false, false)?;
                }
                Ok(())
            }
            Kind::River => {
                let end = plan.stations.last().map_or(0., |s| s.run);
                let n = (cells / 4).max(3);
                let grid = reach(&plan, 0., end, bank, n, true);
                let m = grid[0].len();
                // One strip of bare shore at each side, the wet bed between.
                for (mat, a, b) in [(dry, 0, 4), (wet, 4, m - 5), (dry, m - 5, m - 1)] {
                    for piece in pieces(&grid) {
                        let rows: Vec<Vec<_>> = piece
                            .iter()
                            .map(|r| r[a..=b].iter().map(|&(p, s)| lay(p, s)).collect())
                            .collect();
                        self.slab(mat, &rows, false, false)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// Falling water: a torn sheet with strands in front of it and spray.
    pub(super) fn cascade(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let cells = w.n("cells", 16, 64)?;
        let drops = w.whole("drops", 60, 640)?;
        let foam = w.pop("foam").unwrap_or("Foam");
        // One fall with its lip at the origin, for rivers of great length.
        let only = w.whole("fall", 0, 8)?;
        let plan = parse(w, self.rng.0, mat)?.plan()?;
        if plan.lips.is_empty() {
            return Err(error("cascade needs a river with falls=1 to 8"));
        }
        let b = plan.basin.clone();
        for (k, &lip) in plan.lips.iter().enumerate() {
            if only > 0 && k + 1 != only {
                continue;
            }
            let mut s = station(&plan, lip - 0.01);
            if only > 0 {
                s.at = [0.; 2];
            }
            let salt = b.seed ^ (k as u32 + 1).wrapping_mul(0x9e37_79b9);
            let side = [-s.dir[1], s.dir[0]];
            let full = 0.93 * s.half;
            let throw = 0.3 * b.step.sqrt();
            let top = s.level - b.drop;
            // Middle and half width of each strand and its distance.
            let mut strands = vec![(0., full, 0.)];
            for _ in 0..(1.6 * full).round().clamp(2., 7.) as usize {
                let wide = full * self.rng.between(0.1, 0.24);
                let mid = self.rng.between(-0.86, 0.86) * (full - wide);
                strands.push((mid, wide, self.rng.between(0.05, 0.13)));
            }
            for (i, (mid, wide, front)) in strands.into_iter().enumerate() {
                let salt = salt ^ (i as u32).wrapping_mul(7919);
                let rows = (cells * 3 / 4).max(6);
                let cols = ((wide / full * 2.5 * cells as f64) as usize).clamp(4, 120);
                let sheet: Vec<Vec<[Vec3; 2]>> = (0..=rows)
                    .map(|r| {
                        let t = r as f64 / rows as f64;
                        // Strands start below the lip, where the sheet tears.
                        let t = if i == 0 { t } else { 0.12 + 0.88 * t };
                        // First over the round lip, then a free fall.
                        let ahead = -0.12 + 0.22 * (t * 5.).min(1.) + throw * t + front * t.sqrt();
                        let down = (b.step + 0.1) * t * t * (1. - 0.16 * (1. - t))
                            - if i == 0 { 0.008 } else { 0.018 };
                        // Below the lip the back lies straight behind the front.
                        // Moved down too, it would cut through steep ribs.
                        let under = (1. - 5. * t).max(0.);
                        let ragged = 1. - (0.02 + 0.08 * t) * (1. + noise(t * 6., 3.5, salt));
                        (0..=cols)
                            .map(|c| {
                                let u = 2. * c as f64 / cols as f64 - 1.;
                                let o = mid + wide * ragged * u;
                                // Ribs follow the sheet, also where it narrows.
                                let q = mid + wide * u;
                                let rib = noise(q * 6.5, t * 1.3, salt) * 0.6
                                    + noise(q * 15., t * 2.1, salt ^ 3) * 0.4;
                                let rim = (1. - u.abs().powi(6)).max(0.);
                                let a = ahead
                                    + (0.05 + 0.1 * t)
                                        * b.step.min(1.)
                                        * rib
                                        * rim
                                        * (t * 6.).min(1.);
                                let thick = 0.012 + 0.04 * rim;
                                let at = |a: f64, z: f64| {
                                    v(
                                        s.at[0] + side[0] * o + s.dir[0] * a,
                                        s.at[1] + side[1] * o + s.dir[1] * a,
                                        z,
                                    )
                                };
                                [at(a, top - down), at(a - thick, top - down - thick * under)]
                            })
                            .collect()
                    })
                    .collect();
                self.slab(mat, &sheet, false, false)?;
            }
            // White water where the sheet dives in, thinner downstream.
            let far = 1.25 * b.step.sqrt();
            let (rows, cols) = ((cells / 2).max(5), (cells * 3 / 2).max(10));
            let froth: Vec<Vec<[Vec3; 2]>> = (0..=rows)
                .map(|r| {
                    let t = r as f64 / rows as f64;
                    (0..=cols)
                        .map(|c| {
                            let u = 2. * c as f64 / cols as f64 - 1.;
                            // Straight columns, so that the ragged tip never folds.
                            let o = 1.03 * full * u;
                            let tip = far * (0.72 + 0.4 * noise(o * 1.7, 9.5, salt));
                            let a = throw - 0.16 + tip * t * (1. - 0.35 * u.powi(4));
                            let bump = 0.5 + 0.5 * noise(o * 5.5, a * 5.5, salt ^ 9);
                            let z = top - b.step + 0.012 + 0.09 * bump * (1. - t).powi(2);
                            let p = |z: f64| {
                                v(
                                    s.at[0] + side[0] * o + s.dir[0] * a,
                                    s.at[1] + side[1] * o + s.dir[1] * a,
                                    z,
                                )
                            };
                            [p(z), p(top - b.step + 0.004)]
                        })
                        .collect()
                })
                .collect();
            self.slab(mat, &froth, false, false)?;
            for _ in 0..drops {
                let o = self.rng.between(-0.95, 0.95) * full;
                let f = self.rng.unit();
                let up = self.rng.unit().powi(2) * 0.34 * b.step.sqrt();
                let a = throw + 0.5 * f * f;
                let r = 0.004 + 0.009 * self.rng.unit().powi(2);
                let p = v(
                    s.at[0] + side[0] * o + s.dir[0] * a,
                    s.at[1] + side[1] * o + s.dir[1] * a,
                    top - b.step + 0.02 + up * (1. - f * f),
                );
                self.sphere(foam, p, v(1., 1., 1.5) * r, O, 5)?;
            }
        }
        Ok(())
    }

    /// Upright narrow leaves with a few cattails.
    pub(super) fn reeds(&mut self, mat: &str, w: &mut Words<'_>) -> Result<()> {
        let n = w.length(200)?;
        let height = w.dim()?;
        let spread = w.size_len("spread", 0.3 * height)?;
        let head = w.pop("head");
        for i in 0..n {
            let a = self.rng.between(0., TAU);
            let r = spread * self.rng.unit().sqrt();
            let root = radial(a) * r;
            let lean = radial(a + self.rng.between(-0.7, 0.7)) * self.rng.between(0.03, 0.26);
            let h = height * self.rng.between(0.62, 1.);
            let stem = i % 5 == 2 && head.is_some();
            let lean = if stem { lean * 0.4 } else { lean };
            let at = |t: f64| root + lean * h * t * t + Z * (h * t - 0.12);
            let m = self.rng.pick(mat);
            let wide = if stem { 0.006 } else { 0.014 * height.sqrt() };
            let line: Vec<_> = [0., 0.35, 0.7, 1.]
                .iter()
                .map(|&t| (at(t), wide * (1.05 - 0.9 * t)))
                .collect();
            if stem {
                self.tube(m, &line, 4, 1, 0., 0.)?;
                let (p, q) = (at(0.84), at(0.96));
                self.tube(
                    head.unwrap_or(m),
                    &[
                        (p, 0.012),
                        (p.lerp(q, 0.15), 0.022),
                        (p.lerp(q, 0.85), 0.022),
                        (q, 0.01),
                    ],
                    6,
                    1,
                    0.,
                    0.,
                )?;
            } else {
                // A flat blade with a fold along its middle.
                let turn = self.rng.between(0., PI);
                let x = radial(turn);
                let rings: Vec<Vec<Vec3>> = line
                    .iter()
                    .map(|&(p, r)| {
                        let k = radial(turn + PI / 2.) * (0.25 * r);
                        vec![p - x * r, p - k, p + x * r, p + k * 0.4]
                    })
                    .collect();
                self.loft(m, &rings, "fan")?;
            }
        }
        Ok(())
    }
}

/// Shares of the radius from the middle to the shore, denser outside.
fn inner(n: usize) -> Vec<f64> {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            0.04 + 0.96 * (1. - (1. - t).powf(1.7))
        })
        .collect()
}
/// Rings around a lake: shares of its radius, then metres outside.
fn rings_of(plan: &Plan, n: usize, shares: &[f64], outside: &[f64]) -> Grid {
    let shore = &plan.shore;
    let edge: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let t = (i * shore.len()) as f64 / n as f64;
            let (k, f) = (t as usize, t.fract());
            let (a, b) = (shore[k % shore.len()], shore[(k + 1) % shore.len()]);
            [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
        })
        .collect();
    let ring = |f: &dyn Fn(f64) -> f64| {
        edge.iter()
            .map(|p| {
                let k = f(libm::hypot(p[0], p[1]));
                let q = [p[0] * k, p[1] * k];
                (q, plan.spot(q))
            })
            .collect::<Vec<_>>()
    };
    let mut rows: Vec<_> = shares.iter().map(|s| ring(&|_| *s)).collect();
    for o in outside {
        let row = edge.iter().map(|p| {
            let wide = plan.lake_bank(*p) / plan.basin.bank;
            let k = 1. + 1.12 * o * wide / libm::hypot(p[0], p[1]);
            let q = p.map(|v| v * k);
            (q, plan.spot(q))
        });
        rows.push(row.collect());
    }
    rows
}
/// Rows along the coast, from `up` metres on the beach to the open sea.
fn coast(plan: &Plan, cells: usize, up: f64) -> Grid {
    let [w, d] = plan.basin.size;
    let n = (w / 50. * cells as f64).clamp(24., 150.) as usize;
    // Along the shore from -0.5 to 0.5. A sea before a landscape is far wider
    // than that, so most columns follow the curves of the middle.
    let column = |i: usize| {
        let t = 0.5 - i as f64 / n as f64;
        if !plan.basin.even {
            t
        } else if t.abs() < 0.35 {
            t / 1.4
        } else {
            t.signum() * (0.25 + (t.abs() - 0.35) / 0.6)
        }
    };
    let step = 18. / cells as f64;
    let mut lines = vec![];
    let mut x = -up;
    while x < d {
        lines.push(x);
        // Fine where waves break, wider and wider towards the horizon.
        x += if x < 36. {
            step.max(0.4)
        } else {
            step.max(0.1 * (x - 30.))
        };
    }
    if lines.len() > 2 && d - lines[lines.len() - 1] < 0.4 * step.max(0.1 * (d - 30.)) {
        lines.pop();
    }
    lines.push(d);
    lines
        .iter()
        .map(|&inside| {
            (0..=n)
                .map(|i| {
                    let x = w * column(i);
                    // The far edge is straight.
                    let k = (inside / d).clamp(0., 1.);
                    let [x, y] = plan.beach(x, inside);
                    let p = [x, inside + (y - inside) * (1. - k * k * k)];
                    (p, plan.spot(p))
                })
                .collect()
        })
        .collect()
}
