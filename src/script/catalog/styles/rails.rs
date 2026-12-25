//! Rails around the stairs in the upper room, `long` metres along X. All of
//! them keep to the measures of the plain one, which is a single box for
//! collisions. Two rails meet at the middle of their end posts at a right
//! angle, so no post is as deep as it is wide. Temple, desert, factory and
//! station have theirs beside the rest of their outside.
use super::dwarven::{hewn, lozenge, zigzag};
use super::underworld::vein;
use super::*;

/// Half the depth, how far the ends go on, the foot and the top.
const DEEP: f64 = 0.05;
const OVER: f64 = 0.04;
const FOOT: f64 = -0.015;
const TOP: f64 = 1.03;

/// A bar from post to post. The section holds Y and Z.
fn bar(mat: &str, long: f64, section: &[[f64; 2]]) -> String {
    let ring = |x: f64| section.iter().map(|[y, z]| [x, *y, *z]).collect();
    loft(mat, &[ring(0.), ring(long)])
}
/// The same bar with slanted edges on top.
fn crowned(mat: &str, long: f64, deep: f64, z: [f64; 2]) -> String {
    let edge = (0.4 * (z[1] - z[0])).min(0.5 * deep);
    let line = [
        [-deep, z[0]],
        [deep, z[0]],
        [deep, z[1] - edge],
        [deep - edge, z[1]],
        [edge - deep, z[1]],
        [-deep, z[1] - edge],
    ];
    bar(mat, long, &line)
}
/// A square post with a low point.
fn post(mat: &str, x: f64, half: [f64; 2], z: [f64; 2]) -> String {
    let ring = |k: f64, z: f64| {
        [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
            .map(|[u, v]| [x + k * u * half[0], k * v * half[1], z])
            .to_vec()
    };
    let neck = z[1] - 0.6 * half[0];
    loft(mat, &[ring(1., z[0]), ring(1., neck), ring(0.15, z[1])])
}
/// `n` copies along the rail.
fn along(s: &str, n: usize, step: f64) -> String {
    let more = format!(" repeat={n} by={}\n", show([step, 0., 0.]));
    s.replace('\n', &more)
}
/// Fields of about this length, then their number and measure.
fn fields(long: f64, about: f64) -> (usize, f64) {
    let n = (long / about).round().max(1.);
    (n as usize, long / n)
}
pub(super) fn tube(mat: &str, line: &[([f64; 3], f64)], sides: usize) -> String {
    let line: Vec<_> = line
        .iter()
        .map(|(p, r)| format!("{},{}", show(*p), neat(*r)))
        .collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}

impl Kit<'_> {
    /// Four boards between posts.
    pub(super) fn plain_rail(&self, long: f64) -> String {
        let mat = self.plain().joist;
        let n = (long / 0.9).ceil().max(1.);
        let mut s = String::new();
        for i in 0..=n as usize {
            let x = long * i as f64 / n;
            s += &block(&mat, [x - OVER, -0.04, FOOT], [x + OVER, 0.04, 0.98]);
        }
        for (z, k) in [(0.12, 0.02), (0.4, 0.02), (0.68, 0.02), (0.98, DEEP)] {
            s += &block(&mat, [-OVER, -k, z - 0.02], [long + OVER, k, z + 0.05]);
        }
        s
    }
    /// The plain rail is enough for a layout.
    fn rough(&self) -> bool {
        self.q == Quality::Blockout
    }

    /// Wrought iron with a lattice below a wooden handrail.
    pub(super) fn stone_rail(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [wood, iron] = ["HouseBeam", "HouseIron"].map(|r| self.mat(r));
        let mut s = crowned(&wood, long, 0.042, [0.95, 1.005]);
        for x in [0., long] {
            s += &post(&wood, x, [OVER, DEEP], [FOOT, TOP]);
        }
        for [a, b] in [[0.08, 0.1], [0.79, 0.81], [0.935, 0.955]] {
            s += &block(&iron, [0., -0.014, a], [long, 0.014, b]);
        }
        let (n, step) = fields(long, 0.13);
        let rod = block(
            &iron,
            [step - 0.007, -0.007, 0.09],
            [step + 0.007, 0.007, 0.8],
        );
        if n > 1 {
            s += &along(&rod, n - 1, step);
        }
        let ring = format!(
            "  hoop {iron} 0,0,0 0.056 0.009 sides=4 rot=90,0,0 at={}\n",
            show([0.5 * step, 0., 0.873])
        );
        s += &along(&ring, n, step);
        // A knot on every second rod.
        let knot = format!(
            "  orb {iron} {} 0.017,0.017,0.03 sides=6\n",
            show([step, 0., 0.45])
        );
        s + &if n > 1 {
            along(&knot, n / 2, 2. * step)
        } else {
            String::new()
        }
    }

    /// A parapet of small arches below a coping.
    pub(super) fn castle_rail(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [stone, trim] = ["Stone", "Trim"].map(|r| self.mat(r));
        let mut s = crowned(&stone, long, 0.044, [FOOT, 0.13]);
        s += &crowned(&trim, long, 0.046, [0.88, 0.985]);
        let (n, step) = fields(long, 1.5);
        for i in 0..=n {
            s += &post(&trim, i as f64 * step, [OVER, DEEP], [FOOT, TOP]);
        }
        let (n, step) = fields(long, 0.25);
        let arch = Hole::new("pointed", 0.5 * step, 0.66 * step, 0., 0.7);
        let cell = self.wall(&trim, step, 0.77, [-0.028, 0.028], Some(arch), 0.);
        s + &along(&cell.replace('\n', " at=0,0,0.12\n"), n, step)
    }

    /// Crossed braces between posts, as in the walls of the house.
    pub(super) fn timber_banister(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [oak, plank] = ["Post", "Plank"].map(|r| self.mat(r));
        let mut s = crowned(&oak, long, 0.044, [0.92, 1.]);
        s += &block(&oak, [0., -0.03, 0.06], [long, 0.03, 0.14]);
        s += &block(&oak, [0., -0.024, 0.76], [long, 0.024, 0.81]);
        let (n, step) = fields(long, 0.95);
        for i in 0..=n {
            s += &post(&oak, i as f64 * step, [OVER, DEEP], [FOOT, TOP]);
        }
        let mut cell = String::new();
        for (a, b, y) in [(0., step, -0.011), (step, 0., 0.011)] {
            cell += &beam(&oak, [a, y, 0.12], [b, y, 0.78], 0.08, 0.024);
        }
        // A peg holds both, and short studs carry the handrail.
        let mid = 0.5 * step;
        cell += &block(&oak, [mid - 0.02, -0.032, 0.43], [mid + 0.02, 0.032, 0.47]);
        for k in [0.25, 0.5, 0.75] {
            let x = k * step;
            cell += &block(&plank, [x - 0.018, -0.018, 0.8], [x + 0.018, 0.018, 0.93]);
        }
        s + &along(&cell, n, step)
    }

    /// Two ribbons that weave between round poles, with painted bosses.
    pub(super) fn nordic_banister(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [wood, carve, red, blue] = ["Post", "Carve", "Red", "Blue"].map(|r| self.mat(r));
        let mut s = crowned(&carve, long, DEEP, [0.915, 0.985]);
        for (z, r) in [(0.13, 0.034), (0.8, 0.026)] {
            s += &tube(&wood, &[([0., 0., z], r), ([long, 0., z], r)], 8);
        }
        let (n, step) = fields(long, 1.2);
        for i in 0..=n {
            // Ten sides do not cover themselves after a quarter turn.
            let x = i as f64 * step;
            let line = [
                [0.004, FOOT],
                [OVER, FOOT],
                [0.033, 0.1],
                [0.033, 0.9],
                [OVER, 0.99],
                [0.026, 1.015],
                [0.004, TOP],
            ];
            s += &lathe(&wood, [x, 0., 0.], &line, 10);
            for z in [0.25, 0.68] {
                let band = [[0.02, 0.], [OVER, 0.01], [OVER, 0.045], [0.02, 0.055]];
                s += &lathe(&carve, [x, 0., z], &band, 10);
            }
        }
        // Both cross at every post and in the middle between two bosses.
        let (n, step) = fields(long, 0.4);
        let k = self.q.pick(4, 6, 10);
        for side in [-1., 1.] {
            let rings: Vec<_> = (0..=n * k)
                .map(|i| {
                    let t = std::f64::consts::PI * i as f64 / k as f64;
                    let (a, c) = libm::sincos(t);
                    let (x, z) = (step * i as f64 / k as f64, 0.465 + side * 0.2 * a);
                    // One passes before the other, then behind it.
                    let y = side * 0.012 * c;
                    let w = 0.03 + 0.012 * c.abs();
                    [[-0.01, -w], [0.01, -w], [0.01, w], [-0.01, w]]
                        .map(|[u, v]| [x, y + u, z + v])
                        .to_vec()
                })
                .collect();
            s += &loft(&carve, &rings);
        }
        for i in 0..n {
            let at = [(i as f64 + 0.5) * step, 0.022, 0.465];
            let mat = if i % 2 == 0 { &red } else { &blue };
            s += &cylinder(mat, at, 0.075, 0.044, 10, " angle=90,0,0");
        }
        s
    }

    /// Stems that meet and part again around a leaf.
    pub(super) fn elven_banister(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [trim, leaf, gold] = ["Trim", "Leaf", "Gold"].map(|r| self.mat(r));
        let mut s = String::new();
        for (z, r) in [(0.07, 0.022), (0.955, 0.034)] {
            s += &tube(&trim, &[([0., 0., z], r), ([long, 0., z], r)], 8);
        }
        for x in [0., long] {
            let stalk = [
                [0.004, FOOT],
                [OVER, FOOT],
                [0.034, 0.08],
                [0.019, 0.3],
                [0.024, 0.75],
                [OVER, 0.93],
                [0.03, 0.965],
                [0.004, 0.975],
            ];
            s += &lathe(&trim, [x, 0., 0.], &stalk, 10);
            s += &block(&trim, [x - OVER, -DEEP, FOOT], [x + OVER, DEEP, 0.012]);
            let bud = [
                [0.004, 0.955],
                [0.026, 0.97],
                [0.031, 0.985],
                [0.018, 1.01],
                [0.003, TOP],
            ];
            s += &lathe(&gold, [x, 0., 0.], &bud, 10);
        }
        let (n, step) = fields(long, 0.42);
        let k = self.q.pick(4, 7, 10);
        let mut cell = String::new();
        for side in [-1., 1.] {
            // Narrow at the foot, wide below the handrail.
            let line: Vec<_> = (0..=k)
                .map(|i| {
                    let v = i as f64 / k as f64;
                    let wide = libm::sin(std::f64::consts::PI * v.powf(1.35)) * 0.47 * step;
                    let x = 0.5 * step + side * wide;
                    ([x, side * 0.008, 0.07 + 0.88 * v], 0.017 - 0.005 * v)
                })
                .collect();
            cell += &tube(&trim, &line, 5);
        }
        cell += &format!(
            "  leaf {leaf} {} {} {} normal=0,-1,0\n",
            show([0.5 * step, 0., 0.3]),
            show([0.5 * step, 0., 0.74]),
            neat(0.29 * step)
        );
        cell += &tube(
            &leaf,
            &[
                ([0.5 * step, 0., 0.08], 0.008),
                ([0.5 * step, 0., 0.34], 0.005),
            ],
            4,
        );
        s + &along(&cell, n, step)
    }

    /// Slabs with a ribbon of bronze below a slotted coping.
    pub(super) fn dwarven_rail(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [stone, trim, bronze, ember] =
            ["Stone", "Trim", "Bronze", "Ember"].map(|r| self.mat(r));
        let mut s = hewn(&trim, [0., -0.046, FOOT], [long, 0.046, 0.13], 0.02);
        s += &block(&stone, [0., -0.028, 0.1], [long, 0.028, 0.68]);
        s += &hewn(&trim, [0., -0.04, 0.62], [long, 0.04, 0.7], 0.012);
        s += &hewn(&trim, [0., -0.047, 0.86], [long, 0.047, 0.985], 0.02);
        let (n, step) = fields(long, 1.25);
        for i in 0..=n {
            let x = i as f64 * step;
            s += &hewn(
                &trim,
                [x - OVER, -0.0465, FOOT],
                [x + OVER, 0.0465, 1.],
                0.014,
            );
            s += &hewn(
                &stone,
                [x - 0.03, -0.0482, 0.2],
                [x + 0.03, 0.0482, 0.8],
                0.01,
            );
            s += &hewn(
                &bronze,
                [x - 0.03, -0.042, 0.99],
                [x + 0.03, 0.042, TOP],
                0.012,
            );
            // An ember on both sides of the post.
            s += &plate(&ember, &lozenge([x, 0.5], [0.02, 0.06]), [-DEEP, DEEP]);
        }
        // One ribbon goes through the slab and shows on both faces.
        let (n, step) = fields(long, 0.3);
        s += &zigzag(&bronze, [0., long], [0.22, 0.53], n, 0.022, [-0.037, 0.037]);
        let stub = hewn(
            &stone,
            [0.5 * step - 0.05, -0.034, 0.69],
            [0.5 * step + 0.05, 0.034, 0.87],
            0.01,
        );
        s + &along(&stub, n, step)
    }

    /// Bones that cross like the ribs of a vault, below a spiked bar.
    pub(super) fn underworld_rail(&self, long: f64) -> String {
        if self.rough() {
            return self.plain_rail(long);
        }
        let [stone, bone, dark, core] = ["Stone", "Bone", "Thorn", "Core"].map(|r| self.mat(r));
        let mut s = crowned(&stone, long, 0.044, [FOOT, 0.1]);
        s += &crowned(&dark, long, 0.036, [0.86, 0.93]);
        for x in [0., long] {
            // A shard with a crack of embers.
            let ring = |w: f64, d: f64, z: f64| {
                [
                    [-w, -0.3 * d],
                    [-0.2 * w, -d],
                    [w, -0.5 * d],
                    [0.8 * w, 0.6 * d],
                    [0.1 * w, d],
                    [-0.9 * w, 0.5 * d],
                ]
                .map(|[u, v]| [x + u, v, z])
                .to_vec()
            };
            s += &loft(
                &stone,
                &[
                    ring(OVER, DEEP, FOOT),
                    ring(0.036, 0.046, 0.45),
                    ring(0.034, 0.042, 0.86),
                    ring(0.006, 0.008, TOP),
                ],
            );
            let crack = [
                [0.2, x - 0.002, 0.001],
                [0.36, x + 0.003, 0.005],
                [0.52, x - 0.005, 0.006],
                [0.74, x + 0.002, 0.001],
            ];
            s += &vein(&core, &crack, [-0.0475, 0.0475]);
        }
        let (n, step) = fields(long, 0.36);
        let k = self.q.pick(3, 5, 8);
        let mut cell = String::new();
        for side in [-1., 1.] {
            // Each one leans over to the next foot.
            let line: Vec<_> = (0..=k)
                .map(|i| {
                    let v = i as f64 / k as f64;
                    let x = 0.5 * step - side * 0.5 * step * libm::cos(std::f64::consts::PI * v);
                    let y = side * 0.014;
                    ([x, y, 0.08 + 0.8 * v], 0.026 - 0.01 * v)
                })
                .collect();
            cell += &tube(&bone, &line, 5);
        }
        let mid = 0.5 * step;
        cell += &tube(
            &dark,
            &[([mid, 0., 0.09], 0.016), ([mid, 0., 0.42], 0.002)],
            4,
        );
        for (x, z) in [(0.25 * step, 0.975), (0.75 * step, TOP - 0.002)] {
            let tip = [x + 0.012, 0., z];
            cell += &tube(&dark, &[([x, 0., 0.91], 0.016), (tip, 0.002)], 4);
        }
        s + &along(&cell, n, step)
    }
}
