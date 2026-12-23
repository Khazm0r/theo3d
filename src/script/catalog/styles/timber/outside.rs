//! The outside of a half-timbered house: a plinth of field stones, oak frames
//! with plaster between them, shutters, an upper floor on joists and a steep
//! roof of shingles with dormers and a chimney.
use super::super::openings::{Drawn, Span};
use super::super::outdoors::{part as block, *};
use super::*;

/// How far an upper floor stands out over the lower one.
const JETTY: f64 = 0.2;
/// The plaster and the frame in front of it.
const PLASTER: f64 = 0.035;
const OAK: f64 = 0.085;
const PLINTH: f64 = 0.55;
/// Overhang of the roof at the gables and along the eaves.
const VERGE: f64 = 0.42;
const EAVE: f64 = 0.55;

/// A window or door seen from outside, without its reveal.
struct Bay {
    /// The face of the plaster.
    face: f64,
    low: f64,
    high: f64,
    /// Width of a post.
    post: f64,
}

impl Kit<'_> {
    /// The slope over a room of this width and height of its walls.
    fn timber_slope(&self, [width, height]: [f64; 2]) -> Slope {
        let thick = if width == self.size[0] {
            self.thick
        } else {
            let [share, lo, hi] = self.style.thick;
            (share * width).clamp(lo, hi)
        };
        let out = 0.5 * width + thick;
        let depth = (0.022 * width).clamp(0.14, 0.55).min(0.08 * height);
        let lid = match self.roof {
            "pitched" => depth + (0.01 * width).clamp(0.08, 0.3),
            "beams" => depth + 0.12,
            "flat" => (0.02 * width).clamp(0.2, 1.),
            _ => 0.02,
        };
        let steep = (1.32 - 0.02 * width).clamp(0.85, 1.2);
        let kick = 0.52 * steep;
        let k = 0.6_f64.min(0.3 * out);
        let z = height + lid + 0.08;
        let bend = [out - k, z + k * kick];
        Slope::new(
            vec![
                [out + EAVE, z - EAVE * kick],
                [out, z],
                bend,
                [0., bend[1] + steep * bend[0]],
            ],
            1,
        )
    }
    fn timber_bay(&self, s: &Span) -> Bay {
        let face = if s.raised { JETTY } else { 0. } + PLASTER;
        let slope = self.timber_slope([self.size[0], self.size[2]]);
        let high = if s.covered {
            s.height + if s.deck { 0.3 } else { 0. }
        } else {
            slope.at(0., 0.)[1]
        };
        let low = if s.low > 0. {
            s.low
        } else if s.raised {
            -0.6
        } else {
            -0.3
        };
        Bay {
            face,
            low,
            high,
            post: (0.05 * self.bay).clamp(0.15, 0.24),
        }
    }

    pub(super) fn timber_facade(&mut self, s: &Span) -> Drawn {
        let [plaster, oak, beam_mat, stone] =
            ["Plaster", "Post", "Beam", "Stone"].map(|r| self.mat(r));
        let b = self.timber_bay(s);
        let (l, p) = (s.length, b.post);
        if b.high - b.low < 0.02 || l < 0.02 {
            return Drawn::default();
        }
        let fine = self.q != Quality::Blockout;
        // The plinth carries the ground floor, joists carry an upper one.
        let foot = match (s.low > 0., s.raised) {
            (true, _) => b.low,
            (_, true) => -0.06,
            _ => PLINTH,
        };
        let front = b.face + OAK - PLASTER;
        let hole = s.hole.map(|o| lifted(o, -b.low));
        let mut out = moved(
            &self.wall(&plaster, l, b.high - b.low, [0., b.face], hole, 0.),
            [0., 0., b.low],
        );
        if !fine {
            return Drawn {
                solid: String::new(),
                trim: out,
            };
        }
        let door = s.hole.filter(|_| s.door);
        if s.low <= 0. && !s.raised {
            out += &self.timber_plinth(&stone, l, door);
        }
        // Whole beams along the wall, cut where a door stands.
        let lying = |mat: &str, z: [f64; 2], y: f64| match door {
            Some(o) if z[0] < o.top() => {
                block(mat, [0., 0.01, z[0]], [o.mid - o.half - 0.5 * p, y, z[1]])
                    + &block(mat, [o.mid + o.half + 0.5 * p, 0.01, z[0]], [l, y, z[1]])
            }
            _ => block(mat, [0., 0.01, z[0]], [l, y, z[1]]),
        };
        if s.raised && s.low <= 0. {
            // Ends of the joists below the sill of the upper floor.
            let n = (l / 0.72).round().max(1.);
            for i in 0..n as usize {
                let x = l * (i as f64 + 0.5) / n;
                out += &post(
                    &oak,
                    [x - 0.085, x + 0.085],
                    [0., front + 0.05],
                    [-0.52, -0.31],
                );
            }
            out += &block(&beam_mat, [0., 0.01, -0.6], [l, 0.07, -0.53]);
            out += &lying(&beam_mat, [-0.31, foot], front + 0.02);
            out += &lying(&oak, [-0.19, -0.13], front + 0.045);
        } else {
            out += &lying(&beam_mat, [foot, foot + p], front);
        }
        let sill = if s.raised { foot } else { foot + p };
        let top = b.high - 1.1 * p - if s.deck { 0.3 } else { 0. };
        out += &lying(&beam_mat, [top, top + 1.1 * p], front);
        if s.deck {
            out += &self.timber_rail(l, front, b.high);
        }
        // Half a post at both ends, so that two pieces share a whole one.
        // They stick out a hair, so their sides never lie in those of the wall.
        for x in [[-0.002, 0.5 * p], [l - 0.5 * p, l + 0.002]] {
            out += &block(&oak, [x[0], 0.01, sill], [x[1], front, top]);
        }
        if top - sill > 0.6 {
            out += &match s.hole {
                Some(o) if s.door => self.timber_way(l, o, front, [sill, top], p),
                Some(o) => self.timber_window(l, o, front, [sill, top], p),
                None => {
                    let right = s.from + 0.5 * l > 0.5 * s.whole;
                    let mut t = self.timber_panel([0., l], front, [sill, top], p, right);
                    // A high wall gets its window in the upper half.
                    let z = if top - sill > 4.5 {
                        0.5 * (sill + top)
                    } else {
                        sill
                    };
                    if s.end && (s.raised || z > sill) && l > 1.7 {
                        t += &self.timber_blind(0.5 * l, front, z, top);
                    }
                    t
                }
            };
        }
        Drawn {
            solid: String::new(),
            trim: out,
        }
    }

    /// Field stones along the foot, open for a door.
    fn timber_plinth(&mut self, stone: &str, l: f64, door: Option<Hole>) -> String {
        let (deep, z) = (0.16, -0.3);
        let mut out = String::new();
        let spans = match door {
            Some(o) => vec![[0., o.mid - o.half - 0.02], [o.mid + o.half + 0.02, l]],
            None => vec![[0., l]],
        };
        let c = Courses {
            height: 0.24,
            length: 0.52,
            relief: 0.05,
            bevel: 0.022,
            rough: 0.7,
        };
        for [a, b] in spans {
            if b - a < 0.05 {
                continue;
            }
            out += &block(stone, [a, 0., z], [b, deep - 0.045, PLINTH - 0.01]);
            let s = self.courses(&[stone], b - a, [0., PLINTH - z - 0.05], None, &c);
            out += &turned(&s, b, deep, z);
            // A sloping stone sheds the rain.
            let ring = |x: f64| {
                vec![
                    [x, 0., PLINTH - 0.06],
                    [x, deep + 0.03, PLINTH - 0.06],
                    [x, deep + 0.03, PLINTH - 0.03],
                    [x, 0.05, PLINTH + 0.03],
                    [x, 0., PLINTH + 0.03],
                ]
            };
            out += &loft(stone, &[ring(a), ring(b)]);
        }
        out
    }

    /// A field between two posts without a window: rails, a stud in the
    /// middle and struts that lean against it.
    fn timber_panel(
        &self,
        [x0, x1]: [f64; 2],
        y: f64,
        [low, high]: [f64; 2],
        p: f64,
        right: bool,
    ) -> String {
        let [oak, beam_mat] = ["Post", "Beam"].map(|r| self.mat(r));
        let (l, h) = (x1 - x0, high - low);
        let y = [0.01, y - 0.012];
        let mut s = String::new();
        if l < 3. * p {
            return s;
        }
        let rails = (h / 1.35).round().max(1.) as usize;
        let level = |k: usize| low + h * k as f64 / rails as f64;
        for k in 1..rails {
            let z = level(k);
            s += &block(
                &beam_mat,
                [x0, y[0], z - 0.4 * p],
                [x1, y[1] - 0.008, z + 0.4 * p],
            );
        }
        let mid = 0.5 * (x0 + x1);
        // Narrow fields get one strut from corner to corner.
        let lean = |a: [f64; 2], b: [f64; 2]| {
            let m = 0.5 * (y[0] + y[1] - 0.004);
            beam(
                &oak,
                [a[0], m, a[1]],
                [b[0], m, b[1]],
                0.78 * p,
                y[1] - 0.004 - y[0],
            )
        };
        if l < 1.7 {
            // It rises towards the middle of the wall.
            let [a, b] = if right { [x1, x0] } else { [x0, x1] };
            let k = if right { -0.3 } else { 0.3 } * p;
            return s + &lean([a + k, low], [b - k, level(rails.min(2))]);
        }
        s += &block(
            &oak,
            [mid - 0.5 * p, y[0], low],
            [mid + 0.5 * p, y[1], high],
        );
        let up = level(rails.min(2)).min(low + 1.6 * l);
        for d in [-1., 1.] {
            let side = mid + d * 0.5 * l;
            s += &lean(
                [side - d * 0.75 * p, low],
                [mid + d * 0.45 * p, low + 0.86 * (up - low)],
            );
            // Short curved braces below the plate.
            let k = (0.26 * l).min(0.3 * h);
            let brace = self.brace(
                &oak,
                [side - d * 0.45 * p, high + 0.02],
                -d * k,
                1.2 * k,
                0.62 * p,
                [y[0], y[1] - 0.006],
            );
            s += &brace;
        }
        s
    }

    /// A window between two studs with its ledge, lattice and shutters, a
    /// cross below it and curved braces above.
    fn timber_window(&self, l: f64, o: Hole, y: f64, [low, high]: [f64; 2], p: f64) -> String {
        let [oak, beam_mat] = ["Post", "Beam"].map(|r| self.mat(r));
        let mut s = String::new();
        let rim = 0.62 * p;
        let flat = [0.01, y - 0.012];
        s += &self.frame(&oak, o, -0.012, rim, [0., y + 0.012]);
        // Studs from sill to plate, short ones where the arch is.
        for d in [-1., 1.] {
            let x = o.mid + d * (o.half + 0.5 * rim);
            for z in [[low, o.sill], [o.top() + 0.5 * rim, high]] {
                if z[1] - z[0] > 0.12 {
                    s += &block(
                        &oak,
                        [x - 0.45 * p, flat[0], z[0]],
                        [x + 0.45 * p, flat[1], z[1]],
                    );
                }
            }
        }
        // Rails at the height of the window, from post to post.
        let a = o.half + 0.9 * rim;
        for z in [o.sill - 0.45 * p, o.top() + 0.5 * rim] {
            for x in [[0., o.mid - a], [o.mid + a, l]] {
                if x[1] - x[0] > 0.02 {
                    s += &block(
                        &beam_mat,
                        [x[0], flat[0], z - 0.4 * p],
                        [x[1], flat[1] - 0.008, z + 0.4 * p],
                    );
                }
            }
        }
        // The ledge.
        let ledge = |x: f64| {
            let z = o.sill;
            vec![
                [x, 0., z - 0.09],
                [x, y + 0.08, z - 0.09],
                [x, y + 0.08, z - 0.035],
                [x, 0., z + 0.006],
            ]
        };
        s += &loft(
            &beam_mat,
            &[ledge(o.mid - a - 0.05), ledge(o.mid + a + 0.05)],
        );
        // A cross in the field below.
        let (z0, z1) = (low, o.sill - 0.09);
        if z1 - z0 > 0.45 {
            let x = [o.mid - o.half + 0.2 * p, o.mid + o.half - 0.2 * p];
            for (d, k) in [(0, 0.), (1, 0.007)] {
                let m = 0.5 * (flat[0] + flat[1] - 0.004) - k;
                s += &beam(
                    &oak,
                    [x[d], m, z0],
                    [x[1 - d], m, z1],
                    0.62 * p,
                    flat[1] - 0.004 - flat[0],
                );
            }
        }
        // Struts in the side fields below the rail.
        let gap = o.mid - o.half - rim - 0.5 * p;
        if gap > 0.45 && z1 - z0 > 0.45 {
            for d in [-1., 1.] {
                let far = if d < 0. { 0.6 * p } else { l - 0.6 * p };
                let near = o.mid + d * (o.half + rim + 0.3 * p);
                let m = 0.5 * (flat[0] + flat[1] - 0.004);
                s += &beam(
                    &oak,
                    [far, m, z0],
                    [near, m, z1],
                    0.6 * p,
                    flat[1] - 0.004 - flat[0],
                );
            }
        }
        // Short studs over the lintel.
        let over = o.top() + rim;
        if high - over > 0.5 {
            s += &block(
                &oak,
                [o.mid - 0.4 * p, flat[0], over],
                [o.mid + 0.4 * p, flat[1], high],
            );
        }
        let wide = (o.half - 0.01).min(gap - 0.02);
        if wide > 0.22 {
            for d in [-1., 1.] {
                s += &self.timber_shutter(o, d, wide, y + 0.012);
            }
        }
        s
    }
    /// An open shutter of boards with battens, flat on the wall.
    fn timber_shutter(&self, o: Hole, d: f64, wide: f64, y: f64) -> String {
        let [paint, iron] = ["Paint", "Iron"].map(|r| self.mat(r));
        let (z0, z1) = (o.sill + 0.01, o.top() - 0.01);
        let from = o.half + 0.045;
        let n = (wide / 0.17).round().clamp(2., 6.) as usize;
        let at = |t: f64| o.mid + d * (from + wide * t);
        let mut s = String::new();
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|k| at(k as f64 / n as f64));
            let [a, b] = [a.min(b) + 0.004, a.max(b) - 0.004];
            s += &block(&paint, [a, y, z0], [b, y + 0.028, z1]);
        }
        let [a, b] = [at(0.02), at(0.98)];
        let [a, b] = [a.min(b), a.max(b)];
        let h = z1 - z0;
        for t in [0.14, 0.86] {
            let z = z0 + t * h;
            s += &block(&paint, [a, y + 0.02, z - 0.045], [b, y + 0.052, z + 0.045]);
            s += &block(
                &iron,
                [at(-0.06).min(at(0.45)), y + 0.05, z - 0.014],
                [at(-0.06).max(at(0.45)), y + 0.058, z + 0.014],
            );
        }
        s + &beam(
            &paint,
            [at(0.08), y + 0.034, z0 + 0.18 * h],
            [at(0.92), y + 0.034, z0 + 0.82 * h],
            0.075,
            0.03,
        )
    }
    /// A small window with closed shutters on a wall that has none inside.
    fn timber_blind(&self, mid: f64, y: f64, low: f64, high: f64) -> String {
        let [oak, beam_mat] = ["Post", "Beam"].map(|r| self.mat(r));
        let (z, tall) = (low + 0.3 * (high - low), (0.42 * (high - low)).min(1.5));
        let o = Hole::new("flat", mid, 0.92, z, z + tall);
        let mut s = self.frame(&oak, o, -0.012, 0.11, [0., y + 0.03]);
        s += &block(
            &beam_mat,
            [mid - 0.66, 0., z - 0.09],
            [mid + 0.66, y + 0.09, z - 0.02],
        );
        for d in [-1., 1.] {
            // Turned about the hinge, so it lies in the opening.
            let half = Hole {
                mid: mid + d * 0.957,
                ..o
            };
            s += &self.timber_shutter(half, -d, 0.445, y - 0.004);
        }
        s
    }
    /// The entrance: a heavy frame, two open leaves, a small roof on braces,
    /// a stone step and lanterns.
    fn timber_way(&mut self, l: f64, o: Hole, y: f64, [low, high]: [f64; 2], p: f64) -> String {
        let [oak, beam_mat, stone, board, iron, light] =
            ["Post", "Beam", "Stone", "Board", "Iron", "Light"].map(|r| self.mat(r));
        let rim = (0.8 * p).min(0.24);
        let mut s = self.frame(&oak, o, -0.012, rim, [0., y + 0.05]);
        let a = o.half + rim;
        s += &block(
            &stone,
            [o.mid - a - 0.25, 0., -0.3],
            [o.mid + a + 0.25, 0.95, -0.02],
        );
        // Fields beside and above the door.
        for (i, x) in [[0.5 * p, o.mid - a], [o.mid + a, l - 0.5 * p]]
            .iter()
            .enumerate()
        {
            s += &self.timber_panel(*x, y, [low, high], p, i == 1);
        }
        for d in [-1., 1.] {
            let x = o.mid + d * (a - 0.4 * p);
            s += &block(
                &oak,
                [x - 0.4 * p, 0.01, o.top()],
                [x + 0.4 * p, y - 0.012, high],
            );
        }
        let over = o.top() + rim + 0.9;
        if high - over > 1.2 {
            s += &block(
                &beam_mat,
                [o.mid - a, 0.01, over - 0.5 * p],
                [o.mid + a, y - 0.02, over + 0.3 * p],
            );
            s += &self.timber_panel(
                [o.mid - a + 0.4 * p, o.mid + a - 0.4 * p],
                y,
                [over, high],
                p,
                false,
            );
        }
        // The leaves stand open, flat on the wall.
        let wide = (o.half - 0.02).min(o.mid - a + 0.4);
        let tall = o.spring - 0.03;
        for d in [-1., 1.] {
            let at = |t: f64| o.mid + d * (o.half + 0.03 + wide * t);
            let face = y + 0.055;
            let n = (wide / 0.19).round().clamp(2., 8.) as usize;
            for i in 0..n {
                let [u, v] = [i, i + 1].map(|k| at(k as f64 / n as f64));
                s += &block(
                    &board,
                    [u.min(v) + 0.004, face, 0.03],
                    [u.max(v) - 0.004, face + 0.05, tall],
                );
            }
            for t in [0.13, 0.5, 0.87] {
                let z = t * tall;
                s += &block(
                    &oak,
                    [at(0.02).min(at(0.98)), face + 0.04, z - 0.07],
                    [at(0.02).max(at(0.98)), face + 0.08, z + 0.07],
                );
                s += &block(
                    &iron,
                    [at(-0.03).min(at(0.7)), face + 0.075, z - 0.02],
                    [at(-0.03).max(at(0.7)), face + 0.09, z + 0.02],
                );
            }
        }
        // A small roof over the way in.
        let z = o.top() + rim + 0.12;
        let room = high - z;
        if room > 0.55 {
            let (deep, rise) = (1.15, (0.75_f64).min(room - 0.1));
            let half = (a + wide * 0.55).min(0.5 * l);
            let slope = Slope::new(vec![[deep, z - 0.05], [0., z + rise]], 0);
            let place = |x: f64, w: f64, k: f64| {
                let [y, z] = slope.at(w, k);
                [o.mid + x, y, z]
            };
            let ends = |_: f64| [-half, half];
            let [w0, w1] = slope.ends();
            s += &sheath(&board, &[w0, w1], [-0.05, 0.], &place, &ends);
            let mats = [self.mat("Shingle"), self.mat("Slate")];
            let c = Shingles {
                mats: &[&mats[0], &mats[0], &mats[1]],
                tall: 0.24,
                wide: 0.2,
                thick: 0.03,
                loose: 0.16,
                edge: STRAIGHT,
            };
            s += &self.shingles(&c, 2. * half, [w0, w1], &place, &ends);
            for x in [-half + 0.18, half - 0.18] {
                let x = o.mid + x;
                s += &block(
                    &beam_mat,
                    [x - 0.06, 0., z - 0.2],
                    [x + 0.06, deep - 0.12, z - 0.08],
                );
                // A brace in the plane across the wall.
                s += &beam(&oak, [x, y, z - 0.95], [x, deep - 0.3, z - 0.16], 0.1, 0.1);
                s += &block(
                    &oak,
                    [x - 0.07, 0., z - 1.1],
                    [x + 0.07, y + 0.06, z + rise - 0.1],
                );
            }
            s += &block(
                &beam_mat,
                [o.mid - half + 0.05, deep - 0.24, z - 0.09],
                [o.mid + half - 0.05, deep - 0.12, z + 0.02],
            );
        }
        // Lanterns on the outer edge of both leaves.
        let z = (0.72 * o.top()).max(1.6);
        for d in [-1., 1.] {
            let x = o.mid + d * (o.half + wide + 0.2);
            if x < 0.25 || x > l - 0.25 {
                continue;
            }
            let c = y + 0.2;
            s += &block(
                &iron,
                [x - 0.02, 0., z + 0.3],
                [x + 0.02, c + 0.02, z + 0.34],
            );
            s += &block(
                &iron,
                [x - 0.012, c - 0.012, z + 0.2],
                [x + 0.012, c + 0.012, z + 0.32],
            );
            let ring = |z: f64, r: f64| {
                vec![
                    [x - r, c - r, z],
                    [x + r, c - r, z],
                    [x + r, c + r, z],
                    [x - r, c + r, z],
                ]
            };
            s += &loft(
                &iron,
                &[
                    ring(z + 0.13, 0.1),
                    ring(z + 0.15, 0.1),
                    ring(z + 0.23, 0.02),
                ],
            );
            s += &loft(&iron, &[ring(z - 0.13, 0.05), ring(z - 0.1, 0.085)]);
            s += &loft(&light, &[ring(z - 0.1, 0.05), ring(z + 0.13, 0.065)]);
            for [u, v] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
                s += &beam(
                    &iron,
                    [x + 0.075 * u, c + 0.075 * v, z - 0.11],
                    [x + 0.088 * u, c + 0.088 * v, z + 0.14],
                    0.016,
                    0.016,
                );
            }
        }
        s
    }
    /// A railing on the free edge of a ceiling.
    fn timber_rail(&self, l: f64, y: f64, z: f64) -> String {
        let [oak, beam_mat] = ["Post", "Beam"].map(|r| self.mat(r));
        let y = [y - 0.11, y];
        let mut s = block(&beam_mat, [0., -0.05, z - 0.02], [l, y[1] + 0.03, z + 0.05]);
        for (a, b) in [(0.14, 0.2), (0.92, 1.02)] {
            s += &block(&beam_mat, [0., y[0] + 0.01, z + a], [l, y[1] - 0.01, z + b]);
        }
        let n = (l / 0.16).round().max(1.);
        for i in 0..n as usize {
            let x = l * (i as f64 + 0.5) / n;
            let m = 0.5 * (y[0] + y[1]);
            s += &block(
                &oak,
                [x - 0.025, m - 0.018, z + 0.19],
                [x + 0.025, m + 0.018, z + 0.93],
            );
        }
        for x in [[0., 0.07], [l - 0.07, l]] {
            s += &block(&oak, [x[0], y[0], z], [x[1], y[1], z + 1.06]);
        }
        s
    }

    /// Boarded sides of a flight of stairs: a string along the steps, which
    /// stands on a sill and on studs.
    pub(super) fn timber_steps(&self, [w, run, rise]: [f64; 3], n: usize) -> String {
        let oak = self.mat("Post");
        let up = rise / run;
        let (above, below) = (0.05, 0.2);
        let mut s = String::new();
        // The opening in the floor above is hardly wider than the steps.
        for [out, inner] in [[-0.034, 0.012], [w + 0.034, w - 0.012]] {
            let x = [out.min(inner), out.max(inner)];
            let step = rise / n as f64;
            let line = [
                [-0.03, 0.],
                [-0.03, step + above],
                [(run - (step + above) / up).max(0.), rise],
                [run, rise],
                [run, rise - below],
                [below / up, 0.],
            ];
            let ring = |x: f64| line.iter().map(|[y, z]| [x, *y, *z]).collect();
            s += &loft(&oak, &[ring(x[0]), ring(x[1])]);
            // Sill and studs lie a little behind the string.
            let k = if out < 0. {
                [-0.024, 0.01]
            } else {
                [w - 0.01, w + 0.024]
            };
            s += &block(&oak, [k[0], 0.5 * below / up, 0.], [k[1], run, 0.11]);
            let m = (run / 0.95).round().max(1.) as usize;
            for i in 1..=m {
                let y = run * i as f64 / m as f64 - 0.045;
                let z = up * y - below + 0.06;
                if z > 0.2 {
                    s += &block(
                        &oak,
                        [k[0] + 0.003, y - 0.04, 0.1],
                        [k[1] - 0.003, y + 0.04, z],
                    );
                }
            }
        }
        s
    }

    pub(super) fn timber_corner(&mut self, s: &Span) -> Drawn {
        let [oak, stone] = ["Post", "Stone"].map(|r| self.mat(r));
        let b = self.timber_bay(s);
        let front = b.face + OAK - PLASTER + 0.022;
        // It also covers the edge of the end wall.
        let back = -(self.thick + 0.02).max(0.24);
        let mut trim = String::new();
        if b.high - s.low < 0.05 {
            return Drawn::default();
        }
        let free = s.low <= 0.;
        let low = match (free, s.raised) {
            (false, _) => s.low,
            (_, true) => -0.36,
            _ => PLINTH,
        };
        trim += &post(&oak, [back, front], [back, front], [low, b.high - 0.01]);
        if free && !s.raised {
            let mut z = -0.3;
            for i in 0..4 {
                let k = if i % 2 == 0 { [0.62, 0.4] } else { [0.4, 0.62] };
                let up = z + 0.85 / 4. - 0.008;
                let d = 0.185;
                let ring = |z: f64, c: f64| {
                    vec![
                        [-k[0], -k[1], z],
                        [d - c, -k[1], z],
                        [d - c, d - c, z],
                        [-k[0], d - c, z],
                    ]
                };
                trim += &loft(
                    &stone,
                    &[
                        ring(z, 0.02),
                        ring(z + 0.02, 0.),
                        ring(up - 0.02, 0.),
                        ring(up, 0.02),
                    ],
                );
                z += 0.85 / 4.;
            }
        }
        if free && s.raised {
            // A bracket below the corner of the upper floor.
            let mid = [-0.02, -0.02];
            let tip = [front - 0.05, front - 0.05];
            trim += &beam(
                &oak,
                [mid[0], mid[1], -1.05],
                [tip[0], tip[1], -0.34],
                0.15,
                0.15,
            );
        }
        if s.covered && b.high <= s.height {
            // The posts of both floors meet over the ceiling.
            trim += &block(
                &oak,
                [back, back, b.high - 0.02],
                [0.06, 0.06, b.high + 0.32],
            );
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    fn timber_tiles(&self) -> [String; 2] {
        ["Shingle", "Slate"].map(|r| self.mat(r))
    }
    pub(super) fn timber_eaves(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" || s.length < 0.05 {
            return Drawn::default();
        }
        let [oak, board] = ["Post", "Board"].map(|r| self.mat(r));
        let slope = self.timber_slope([self.size[0], self.size[2]]);
        let out = self.half[0] + self.thick;
        let place = |x: f64, w: f64, k: f64| {
            let [d, z] = slope.at(w, k);
            [x, d - out, z]
        };
        let edges = [None, None];
        let ends = ends(s, &slope, &edges, VERGE);
        let [w0, _] = slope.ends();
        let mut trim = sheath(&board, &[w0, 0.02], [-0.045, 0.], &place, &ends);
        if self.q != Quality::Blockout {
            let mats = self.timber_tiles();
            let c = Shingles {
                mats: &[&mats[0], &mats[0], &mats[1]],
                ..self.timber_cover()
            };
            trim += &self.shingles(&c, s.length, [w0 - 0.04, 0.], &place, &ends);
            // Feet of the rafters.
            let [a, b] = ends(0.);
            let n = ((b - a) / 0.75).round().max(1.);
            for i in 0..n as usize {
                let x = a + (b - a) * (i as f64 + 0.5) / n;
                let [p, q] = [w0 + 0.05, 0.05].map(|w| place(x, w, -0.115));
                trim += &beam(&oak, p, q, 0.1, 0.14);
            }
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    fn timber_cover(&self) -> Shingles<'static> {
        let big = self.q.pick(1.6, 1.15, 0.85);
        Shingles {
            mats: &[],
            tall: 0.27 * big,
            wide: 0.24 * big,
            thick: 0.035,
            loose: 0.2,
            edge: STRAIGHT,
        }
    }

    pub(super) fn timber_gable(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" {
            return Drawn::default();
        }
        let [plaster, oak, beam_mat, carve] =
            ["Plaster", "Post", "Beam", "Board"].map(|r| self.mat(r));
        let slope = self.timber_slope([self.size[0], self.size[2]]);
        let b = self.timber_bay(s);
        let (l, p) = (s.length, b.post);
        let mid = 0.5 * l;
        let front = b.face + OAK - PLASTER;
        let base = slope.at(0., 0.)[1];
        let ridge = slope.ridge();
        let under = |x: f64| slope.height((x - mid).abs()) - 0.03;
        // The plaster ends inside the boards below the shingles.
        let mut trim = below(&plaster, &slope, mid, base - 0.05, [0., b.face]);
        let verge = b.face.max(0.) + VERGE;
        if self.q == Quality::Blockout {
            return Drawn {
                solid: String::new(),
                trim,
            };
        }
        // Studs, rails and struts up to the slope.
        let flat = [0.01, front];
        let rise = ridge - base;
        let reach = |z: f64| (slope.at(0., 0.)[0] - slope.depth(z + 0.12)).max(0.);
        let floors = (rise / 1.5).round().max(1.) as usize;
        let level = |k: usize| base + rise * k as f64 / floors as f64;
        trim += &block(
            &beam_mat,
            [0., flat[0], base - 0.02],
            [l, front + 0.02, base + 1.1 * p],
        );
        for k in 1..floors {
            let z = level(k);
            let a = reach(z + 0.5 * p);
            if a > 0.4 {
                trim += &block(
                    &beam_mat,
                    [mid - a, flat[0], z - 0.5 * p],
                    [mid + a, front, z + 0.5 * p],
                );
            }
        }
        // A small window in the middle of the gable.
        let window = (rise > 2.6).then(|| {
            let half = (0.055 * l).clamp(0.3, 0.5);
            Hole::new("flat", mid, 2. * half, base + 0.8, base + 0.8 + 2.5 * half)
        });
        let step = (l / (l / 1.35).round()).max(0.9);
        let n = (mid / step).floor() as i64;
        for i in -n..=n {
            let x = mid + i as f64 * step;
            let top = under(x) - 0.1;
            let mut spans = vec![[base + p, top]];
            if let Some(o) = window.filter(|o| (x - o.mid).abs() < o.half + 0.5 * p) {
                spans = vec![[base + p, o.sill], [o.top(), top]];
            }
            for z in spans {
                if z[1] - z[0] > 0.2 {
                    trim += &block(
                        &oak,
                        [x - 0.42 * p, flat[0], z[0]],
                        [x + 0.42 * p, front - 0.012, z[1]],
                    );
                }
            }
        }
        // Two long struts lean towards the ridge.
        for d in [-1., 1.] {
            let from = [mid + d * 0.62 * mid, base + p];
            let to = [mid + d * 0.16 * mid, base + 0.62 * rise];
            let m = 0.5 * (flat[0] + front - 0.02);
            trim += &beam(
                &oak,
                [from[0], m, from[1]],
                [to[0], m, to[1]],
                0.8 * p,
                front - 0.02 - flat[0],
            );
        }
        if let Some(o) = window {
            trim += &self.frame(&oak, o, -0.01, 0.6 * p, [0., front + 0.02]);
            trim += &self.timber_pane(o, b.face + 0.004);
            let wide = o.half - 0.01;
            for d in [-1., 1.] {
                trim += &self.timber_shutter(o, d, wide, front + 0.012);
            }
        }
        // Purlins look out below the boards along the edge.
        let y = verge - 0.05;
        let purlin = |x: f64| {
            let z = under(x) - 0.03;
            block(
                &oak,
                [x - 0.09, 0., z - 0.24],
                [x + 0.09, y - 0.04, z - 0.02],
            )
        };
        trim += &purlin(mid);
        for (d, near) in [-1., 1.].into_iter().zip(s.beside) {
            for t in [0.5, 0.97] {
                trim += &purlin(mid + d * t * mid);
            }
            // It stops at the wall of a room beside it.
            let [w0, w1] = slope.ends();
            let w0 = if near > s.height - 0.6 { 0. } else { w0 };
            let steps = slope.steps([w0, w1]);
            let rings: Vec<_> = steps
                .iter()
                .enumerate()
                .map(|(i, &w)| {
                    // Wider towards the foot.
                    let deep = 0.26 - 0.05 * i as f64 / steps.len() as f64;
                    let at = |k: f64, y: f64| {
                        let [x, z] = slope.at(w, k);
                        // Both boards meet in an upright joint at the ridge.
                        let x = if w == w1 { 0. } else { x };
                        [mid + d * x, y, z]
                    };
                    let k = if w == w1 { 1.35 } else { 1. };
                    vec![
                        at(0.03, y),
                        at(-deep * k, y),
                        at(-deep * k, y + 0.045),
                        at(0.03, y + 0.045),
                    ]
                })
                .collect();
            trim += &loft(&carve, &rings);
        }
        // A turned post hangs from the ridge.
        let z = ridge - 0.95;
        let line = [
            [0.012, 0.],
            [0.05, 0.05],
            [0.075, 0.12],
            [0.04, 0.2],
            [0.06, 0.26],
            [0.06, 1.2],
            [0.085, 1.26],
            [0.045, 1.36],
            [0.07, 1.46],
            [0.012, 1.62],
        ];
        trim += &lathe(&oak, [mid, y + 0.02, z], &line, self.q.pick(6, 8, 14));
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    /// Dark glass with a lattice, where no room lies behind.
    fn timber_pane(&self, o: Hole, y: f64) -> String {
        let [pane, oak] = ["Pane", "Post"].map(|r| self.mat(r));
        plate(&pane, &o.path(4, 0.), [y, y + 0.012])
            + &self.bars(&oak, o, [2, 3], 0.045, [y, y + 0.035])
    }

    pub(super) fn timber_roof(&mut self, s: &Span) -> Drawn {
        if self.roof == "open" {
            return Drawn::default();
        }
        let [plaster, oak, board] = ["Plaster", "Post", "Board"].map(|r| self.mat(r));
        let slope = self.timber_slope([self.size[0], self.size[2]]);
        let others = s.valley.map(|v| v.map(|v| self.timber_slope(v)));
        let ends = ends(s, &slope, &others, VERGE);
        let [_, w1] = slope.ends();
        let mut trim = String::new();
        let fine = self.q != Quality::Blockout;
        let mats = self.timber_tiles();
        let c = Shingles {
            mats: &[&mats[0], &mats[0], &mats[1]],
            ..self.timber_cover()
        };
        for side in [-1., 1.] {
            let place = |y: f64, w: f64, k: f64| {
                let [x, z] = slope.at(w, k);
                [side * x, y, z]
            };
            trim += &sheath(&board, &slope.steps([0., w1]), [-0.045, 0.], &place, &ends);
            if fine {
                trim += &self.shingles(&c, s.length, [0., w1], &place, &ends);
            }
        }
        // Boards on the ridge.
        let ridge = slope.ridge();
        let [a, b] = ends(w1);
        for side in [-1., 1.] {
            let ring = |y: f64| {
                let [p, q] = [w1, w1 - 0.24].map(|w| slope.at(w, 0.045));
                vec![
                    [0., y, p[1] + 0.012],
                    [side * q[0], y, q[1]],
                    [side * q[0], y, q[1] + 0.035],
                    [0., y, p[1] + 0.055],
                ]
            };
            trim += &loft(&oak, &[ring(a), ring(b)]);
        }
        // Walls below the open ends of the roof.
        for (k, y) in [(0, -s.thick), (1, s.length)] {
            if s.reach[k] == 0. || others[k].is_some() {
                continue;
            }
            let low = s.height.min(self.size[2]);
            let thin = s.thick.min(s.reach[k]);
            let y = if k == 0 { [-thin, 0.] } else { [y, y + thin] };
            // Boards on the side of the room.
            let m = 0.5 * (y[0] + y[1]);
            let [face, back] = if k == 0 {
                [[y[0], m], [m, y[1]]]
            } else {
                [[m, y[1]], [y[0], m]]
            };
            trim += &below(&plaster, &slope, 0., low, face);
            trim += &below(&board, &slope, 0., low, back);
        }
        let n = (s.whole / s.length).round() as usize;
        let i = (s.from / s.length).round() as usize;
        let i = i.min(n - 1 - i.min(n - 1));
        let rise = ridge - slope.at(0., 0.)[1];
        if fine && rise > 3. && s.length > 2.2 && (i % 2 == 1 || n == 1) {
            for (k, side) in [-1., 1.].into_iter().enumerate() {
                if s.beside[k] == 0. {
                    trim += &self.timber_dormer(s, &slope, side);
                }
            }
        }
        // The chimney of the larger rooms stands beside the ridge.
        if fine && s.reach[1] > 0. && s.whole * self.size[0] > 64. {
            trim += &self.timber_chimney(0.62 * s.length, &slope);
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }
    fn timber_chimney(&mut self, y: f64, slope: &Slope) -> String {
        let [brick, stone] = ["Brick", "Stone"].map(|r| self.mat(r));
        let x = (0.13 * self.size[0]).max(0.7);
        let (z, top) = (slope.height(x + 0.45) - 0.3, slope.ridge() + 1.);
        let [a, b] = [0.36, 0.46];
        let layer = |g: f64, z: [f64; 2], mat: &str| {
            block(
                mat,
                [x - a - g, y - b - g, z[0]],
                [x + a + g, y + b + g, z[1]],
            )
        };
        let mut s = layer(0., [z, top], &brick);
        s += &layer(
            0.05,
            [slope.height(x) - 0.2, slope.height(x - 0.4) + 0.1],
            &stone,
        );
        s += &layer(0.045, [top - 0.2, top - 0.1], &brick);
        s += &layer(0.09, [top - 0.1, top], &stone);
        for d in [-0.22, 0.22] {
            let line = [
                [0.02, 0.],
                [0.13, 0.],
                [0.11, 0.28],
                [0.13, 0.3],
                [0.13, 0.34],
                [0.02, 0.34],
            ];
            s += &lathe(
                &brick,
                [x, y + d, top - 0.01],
                &line,
                self.q.pick(6, 10, 16),
            );
        }
        s
    }
    /// A dormer with its own gable in the middle of a bay.
    fn timber_dormer(&mut self, s: &Span, slope: &Slope, side: f64) -> String {
        let [plaster, oak, board, beam_mat] =
            ["Plaster", "Post", "Board", "Beam"].map(|r| self.mat(r));
        let wall = slope.at(0., 0.)[0];
        let a = (0.2 * s.length).clamp(0.62, 0.9);
        let mid = 0.5 * s.length;
        let x = wall - 1.15;
        let z0 = slope.height(x);
        let zt = z0 + 1.45;
        let zr = zt + 1.05 * a;
        if zr > slope.ridge() - 0.35 {
            return String::new();
        }
        // The front faces +Y in a frame of its own: along, out, up.
        let turn = |p: [f64; 3]| [side * p[1], mid + p[0], p[2]];
        let quad = |mat: &str, line: &[[f64; 2]], y: [f64; 2]| {
            let ring = |y: f64| line.iter().map(|[u, z]| turn([*u, y, *z])).collect();
            loft(mat, &[ring(y[0]), ring(y[1])])
        };
        let front = [[-a, z0 - 0.2], [-a, zt], [0., zr], [a, zt], [a, z0 - 0.2]];
        let mut t = quad(&plaster, &front, [x - 0.1, x]);
        let bar = |mat: &str, u: [f64; 2], z: [f64; 2], y: [f64; 2]| {
            let line = [[u[0], z[0]], [u[1], z[0]], [u[1], z[1]], [u[0], z[1]]];
            quad(mat, &line, y)
        };
        let p = 0.13;
        let y = [x - 0.02, x + 0.05];
        for d in [-1., 1.] {
            let u = [d * a, d * (a - p)];
            t += &bar(&oak, [u[0].min(u[1]), u[0].max(u[1])], [z0 - 0.15, zt], y);
            // Cheeks between the front and the roof.
            let back = wall - slope.depth(zt);
            let ring = |u: f64| {
                vec![
                    turn([u, x - 0.05, z0 - 0.1]),
                    turn([u, x - 0.05, zt]),
                    turn([u, back - 0.1, zt]),
                ]
            };
            t += &loft(&board, &[ring(d * (a - 0.06)), ring(d * a)]);
        }
        t += &bar(
            &beam_mat,
            [-a - 0.03, a + 0.03],
            [zt - p, zt + 0.02],
            [y[0], y[1] + 0.02],
        );
        t += &bar(
            &beam_mat,
            [-a - 0.06, a + 0.06],
            [z0 + 0.12, z0 + 0.22],
            [y[0], y[1] + 0.07],
        );
        t += &bar(&oak, [-0.05, 0.05], [zt, zr - 0.05], y);
        // The window.
        let (w, z) = (a - p - 0.02, [z0 + 0.22, zt - p]);
        t += &bar(&self.mat("Pane"), [-w, w], z, [x, x + 0.012]);
        for u in [-w + 0.025, 0., w - 0.025] {
            t += &bar(&oak, [u - 0.025, u + 0.025], z, [x, x + 0.04]);
        }
        for k in 0..=3 {
            let v = z[0] + 0.02 + (z[1] - z[0] - 0.04) * k as f64 / 3.;
            t += &bar(&oak, [-w, w], [v - 0.02, v + 0.02], [x, x + 0.035]);
        }
        // Its roof runs back into the large one.
        let hang = 0.28;
        let steep = (zr - zt) / a;
        let small = Slope::new(
            vec![
                [a + 0.2, zt - 0.2 * steep + 0.05],
                [a, zt + 0.05],
                [0., zr + 0.05],
            ],
            1,
        );
        let [w0, w1] = small.ends();
        let mats = self.timber_tiles();
        let c = Shingles {
            mats: &[&mats[0], &mats[0], &mats[1]],
            tall: 0.23,
            wide: 0.24,
            ..self.timber_cover()
        };
        for d in [-1., 1.] {
            let place = |v: f64, w: f64, k: f64| {
                let [u, z] = small.at(w, k);
                turn([d * u, v, z])
            };
            let ends = |w: f64| {
                let back = wall - slope.depth(small.at(w, 0.)[1]);
                [back - 0.15, x + hang]
            };
            t += &sheath(&board, &small.steps([w0, w1]), [-0.04, 0.], &place, &ends);
            t += &self.shingles(&c, 1.2, [w0 - 0.03, w1], &place, &ends);
            // Boards along the edge.
            let rings: Vec<_> = [w0, w1]
                .iter()
                .map(|&w| {
                    let at = |k: f64, v: f64| {
                        let [u, z] = small.at(w, k);
                        turn([if w == w1 { 0. } else { d * u }, v, z])
                    };
                    let k = if w == w1 { 1.3 } else { 1. };
                    vec![
                        at(0.02, x + hang - 0.01),
                        at(-0.14 * k, x + hang - 0.01),
                        at(-0.14 * k, x + hang + 0.025),
                        at(0.02, x + hang + 0.025),
                    ]
                })
                .collect();
            t += &loft(&board, &rings);
        }
        t
    }

    /// Boards in the frame of the style around a doorway between two rooms.
    pub(super) fn timber_doorway(&mut self, s: &Span) -> Drawn {
        let [width, _, height] = self.size;
        let [wall, board, oak, beam_mat, stone] =
            ["Wall", "Board", "Post", "Beam", "Stone"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let (l, h, t) = (s.length, s.height, s.thick);
        let relief = if fine { 0.025 } else { 0. };
        let mut solid = self.wall(&board, l, h, [relief, t], s.hole, 0.);
        if let Some(o) = s.hole {
            solid += &block(
                &stone,
                [o.mid - o.half - 0.02, 0., -0.1],
                [o.mid + o.half + 0.02, t, 0.],
            );
        }
        if !fine {
            return Drawn {
                solid,
                trim: String::new(),
            };
        }
        // The same measures as in the walls beside it.
        let free = h.min(height);
        let foot = (0.07 * height).clamp(0.2, 0.7);
        let p = (0.075 * self.bay).min(0.045 * width).clamp(0.1, 0.42);
        let rim = s.hole.map_or(0., |o| {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            (0.14 * o.half).clamp(0.11, 0.3).min(0.8 * room)
        });
        let cladding = Courses {
            height: (0.034 * height).clamp(0.19, 0.6),
            length: 1e9,
            relief,
            bevel: 0.016,
            rough: 0.35,
        };
        let cut = s.hole.map(|o| (o, 0.6 * rim));
        let mut trim = self.courses(&[&wall, &wall, &board], l, [foot, h], cut, &cladding);
        let sides = match s.hole {
            Some(o) => vec![
                [0., o.mid - o.half - 0.5 * rim],
                [o.mid + o.half + 0.5 * rim, l],
            ],
            None => vec![[0., l]],
        };
        for [a, b] in sides {
            if b - a < 0.02 {
                continue;
            }
            trim += &block(&stone, [a, -0.05, 0.], [b, 0.05, foot]);
            trim += &block(
                &beam_mat,
                [a, -0.45 * p, foot - 0.01],
                [b, 0.03, foot + 0.7 * p],
            );
        }
        let under = free - 0.9 * p;
        let vault = self.roof == "vault" && !s.end;
        if !vault && s.hole.is_none_or(|o| o.top() + rim < under) {
            trim += &block(&beam_mat, [0., -0.6 * p, under], [l, 0.03, free]);
        }
        if s.end {
            // Posts at the same places as in a closed end wall.
            let k = 0.5 * p;
            let n = (width / (1.25 * self.bay)).round().clamp(2., 8.) as usize;
            for i in 1..n {
                let x = t + width * i as f64 / n as f64;
                if s.hole
                    .is_none_or(|o| (x - o.mid).abs() > o.half + rim + 1.2 * p)
                {
                    trim += &post(&oak, [x - k, x + k], [-0.6 * p, 0.03], [foot, h]);
                }
            }
        }
        let Some(o) = s.hole else {
            return Drawn { solid, trim };
        };
        trim += &self.frame(&oak, o, -0.01, rim, [-0.7 * p, t]);
        // A lintel with pegs, and curved braces that carry it.
        let (z, a) = (o.top() + rim, o.half + 1.7 * rim);
        if o.rise == 0. && z + 0.8 * rim < under && o.mid - a > 0. && o.mid + a < l {
            trim += &block(
                &beam_mat,
                [o.mid - a, -0.85 * p, z - 0.02],
                [o.mid + a, 0.03, z + 0.7 * rim],
            );
        }
        if o.rise == 0. {
            let k = (0.3 * o.half).min(o.top() - 2.02);
            if k > 0.08 {
                for d in [-1., 1.] {
                    trim += &self.brace(
                        &oak,
                        [o.mid + d * (o.half + 0.02), o.top() + 0.02],
                        -d * k,
                        k,
                        0.45 * k,
                        [-0.5 * p, 0.6 * t],
                    );
                }
            }
        }
        Drawn { solid, trim }
    }
}
