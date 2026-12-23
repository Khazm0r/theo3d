//! The factory from outside: brick piers around the glazing, corbelled
//! cornices, saw-tooth roofs, a stack, and doorways with steel frames.
use super::super::leans::Lean;
use super::super::openings::{Drawn, Span};
use super::*;

/// Only buildings need these: dark glass, roofing felt and hard-fired brick.
pub(super) const MATERIALS: &str = r#"mat ThIndustrialPane 3a4d55 rough=.12 metal=.1
mat ThIndustrialFelt 45453f detail=concrete dirt=.3 rough=.95
mat ThIndustrialClinker 5e2f25 6f665b texture=brick scale=.75,.75 texels=512 detail=stone frequency=1.7 contrast=.3 bump=.06 rough=.84"#;

/// How far the piers stand before the wall.
const PIER: f64 = 0.16;

fn ring4(p: [[f64; 3]; 4]) -> Vec<[f64; 3]> {
    p.to_vec()
}
/// A solid with a section in Y and Z, drawn along X.
fn along_x(mat: &str, x: [f64; 2], section: &[[f64; 2]]) -> String {
    let ring = |x: f64| section.iter().map(|[y, z]| [x, *y, *z]).collect();
    loft(mat, &[ring(x[0]), ring(x[1])])
}
fn pipe(mat: &str, points: &[[f64; 3]], r: f64, sides: usize) -> String {
    let line: Vec<_> = points
        .iter()
        .map(|p| format!("{},{}", show(*p), neat(r)))
        .collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}

impl Kit<'_> {
    /// Saw teeth need some width, small rooms get a flat roof.
    fn industrial_shed(&self) -> bool {
        self.roof == "beams" && !self.place.passage && self.size[0] >= 6. && self.bay >= 1.9
    }
    /// The upper side of the closed roof.
    fn industrial_level(&self) -> f64 {
        match self.roof {
            "beams" => self.top + 0.26,
            "flat" => self.top + (0.02 * self.size[0]).clamp(0.2, 1.) + 0.02,
            _ => self.ends_top(),
        }
    }

    /// Brick around a steel frame below a girder. In an end wall a sliding
    /// leaf stands open beside it, as at the entrance.
    pub(super) fn industrial_doorway(&mut self, s: &Span) -> Drawn {
        let height = self.size[2];
        let (l, t) = (s.length, s.thick);
        let [brick, concrete, steel, frame, deck, paint, light] = [
            "Brick", "Concrete", "Steel", "Frame", "Deck", "Paint", "Light",
        ]
        .map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let mut solid = self.wall(&brick, l, s.height, [0., t], s.hole, 0.);
        let mut trim = String::new();
        let foot = snap((0.05 * height).clamp(0.2, 0.8), COURSES);
        let free = self.top.min(height);
        let feet = s.hole.map_or(vec![[0., l]], |o| {
            vec![[0., o.mid - o.half], [o.mid + o.half, l]]
        });
        for x in feet {
            trim += &block(&concrete, [x[0], -0.03, 0.], [x[1], 0.02, foot]);
        }
        let band = free - 0.045 * height;
        if !s.end && self.roof != "vault" && s.hole.is_none_or(|o| o.top() < band - 0.1) {
            trim += &block(&concrete, [0., -0.03, band], [l, 0.02, free]);
        }
        let Some(o) = s.hole else {
            return Drawn { solid, trim };
        };
        let [a, b] = [o.mid - o.half, o.mid + o.half];
        solid += &block(&concrete, [a - 0.02, 0., -0.1], [b + 0.02, t, 0.]);
        trim += &block(&deck, [a, 0.04, -0.02], [b, t - 0.04, 0.005]);
        let near = a.min(l - b);
        let rim = (0.12 * o.half).clamp(0.09, 0.2).min(0.8 * near.max(0.1));
        let back = if s.outside { t + 0.05 } else { t };
        trim += &self.frame(&steel, o, -0.01, rim, [-0.09, back]);
        if let Some([p, q, _]) = s.way {
            // The end of a passage shows the back of this wall.
            for x in [[p, a - rim], [b + rim, q]] {
                if x[1] - x[0] > 0.02 {
                    trim += &block(&concrete, [x[0], t - 0.02, 0.], [x[1], t + 0.03, foot]);
                }
            }
            trim += &self.frame(&steel, o, -0.01, rim, [t - 0.02, t + 0.07]);
        }
        if !fine {
            return Drawn { solid, trim };
        }
        // Marks on the jambs, seen from both sides.
        for x in [a - 0.012, b - 0.008] {
            trim += &block(&paint, [x + 0.004, -0.094, 0.05], [x + 0.016, -0.02, 1.1]);
        }
        let top = o.top();
        let mut over = top + rim;
        if o.rise == 0. && over + 0.34 < free {
            // The girder carries the brick above the opening.
            let more = if s.end { 0.35 } else { rim };
            let [p, q] = [(a - more).max(0.02), (b + more).min(l - 0.02)];
            let z = [over, over + 0.24];
            trim += &block(&steel, [p, -0.1, z[0]], [q, 0.02, z[0] + 0.035]);
            trim += &block(&steel, [p, -0.1, z[1] - 0.035], [q, 0.02, z[1]]);
            trim += &block(&steel, [p, -0.04, z[0]], [q, 0.02, z[1]]);
            let n = ((q - p) / 0.45).round().max(2.) as usize;
            for i in 0..=n {
                let x = p + 0.03 + (q - p - 0.06) * i as f64 / n as f64;
                trim += &block(&steel, [x - 0.012, -0.09, z[0]], [x + 0.012, 0., z[1]]);
            }
            over = z[1];
        }
        // A bulkhead lamp above the way.
        if over + 0.5 < free {
            let z = over + 0.24;
            trim += &block(
                &frame,
                [o.mid - 0.17, -0.05, z - 0.1],
                [o.mid + 0.17, 0.02, z + 0.1],
            );
            trim += &format!(
                "  orb {light} {} 0.12,0.08,0.065 sides=12\n",
                show([o.mid, -0.05, z])
            );
            for x in [-0.09, 0., 0.09] {
                trim += &block(
                    &frame,
                    [o.mid + x - 0.008, -0.145, z - 0.09],
                    [o.mid + x + 0.008, -0.03, z + 0.09],
                );
            }
        }
        // The leaf hangs on a rail on the side with more room.
        let right = l - b >= a;
        let room = if right { l - b } else { a } - self.thick - 0.25;
        let w = (2. * o.half).min(room);
        if s.end && o.rise == 0. && w > 0.6 {
            let k = if right { 1. } else { -1. };
            let x = |d: f64| o.mid + k * (o.half + d);
            let mut slab = |mat: &str, p: f64, q: f64, y: [f64; 2], z: [f64; 2]| {
                let [p, q] = [x(p), x(q)];
                trim += &block(mat, [p.min(q), y[0], z[0]], [p.max(q), y[1], z[1]]);
            };
            let start = 0.3 * rim;
            let high = top + 0.05;
            slab(
                &frame,
                -2. * o.half,
                w + start,
                [-0.2, -0.105],
                [high, high + 0.08],
            );
            let n = (w / 0.32).round().clamp(2., 10.) as usize;
            for i in 0..n {
                let [p, q] = [i, i + 1].map(|i| start + w * i as f64 / n as f64);
                slab(&deck, p + 0.01, q - 0.01, [-0.155, -0.11], [0.06, high]);
            }
            for z in [0.16, 0.5 * top, top - 0.12] {
                slab(
                    &steel,
                    start,
                    start + w,
                    [-0.2, -0.12],
                    [z - 0.06, z + 0.06],
                );
            }
            slab(
                &paint,
                start + 0.05,
                start + 0.09,
                [-0.26, -0.2],
                [0.95, 1.3],
            );
        }
        Drawn { solid, trim }
    }

    /// A rail of steel tube with a toe board and wire mesh.
    pub(super) fn industrial_rail(&self, l: f64) -> String {
        let [frame, paint, metal] = ["Frame", "Paint", "Pipe"].map(|r| self.mat(r));
        let sides = self.q.pick(6, 8, 12);
        let mut s = block(&frame, [-0.03, -0.012, -0.015], [l + 0.03, 0.012, 0.13]);
        let n = (l / 1.2).ceil().max(1.) as usize;
        for i in 0..=n {
            let x = l * i as f64 / n as f64;
            s += &pipe(&paint, &[[x, 0., -0.015], [x, 0., 0.97]], 0.024, sides);
            s += &block(&frame, [x - 0.05, -0.05, -0.015], [x + 0.05, 0.05, 0.012]);
        }
        for (z, r) in [(0.97, 0.028), (0.54, 0.018)] {
            s += &pipe(&paint, &[[-0.03, 0., z], [l + 0.03, 0., z]], r, sides);
        }
        // Thin bars instead of a mesh, which would flicker from afar.
        let n = (l / 0.14).round().max(2.);
        let step = l / n;
        s + &format!(
            "  box {metal} {} 0.012,0.012,0.4 repeat={n} by={}\n",
            show([0.5 * step, 0., 0.33]),
            show([step, 0., 0.])
        )
    }
    /// Steel cheeks, yellow edges and a handrail on both sides.
    pub(super) fn industrial_steps(&self, [w, run, rise]: [f64; 3], n: usize) -> String {
        let [steel, deck, paint] = ["Steel", "Deck", "Paint"].map(|r| self.mat(r));
        let (tread, step) = (run / n as f64, rise / n as f64);
        let sides = self.q.pick(6, 8, 12);
        let up = rise / run;
        let mut s = String::new();
        for x in [-0.06, w + 0.01] {
            let line = [
                [-0.12, 0.],
                [-0.12, 0.2],
                [run, rise + 0.24],
                [run, rise - 0.12],
                [0.12 / up, 0.],
            ];
            s += &along_x(&steel, [x, x + 0.05], &line);
        }
        for i in 0..n {
            let (y, z) = (i as f64 * tread, (i as f64 + 1.) * step);
            s += &block(
                &deck,
                [0.02, y - 0.005, z - 0.01],
                [w - 0.02, y + tread - 0.02, z + 0.006],
            );
            s += &block(
                &paint,
                [0.02, y - 0.028, z - 0.045],
                [w - 0.02, y + 0.035, z + 0.01],
            );
        }
        let m = (run / 1.3).ceil().max(1.) as usize;
        for x in [-0.035, w + 0.035] {
            let at = |k: f64, z: f64| [x, k * run, k * rise + z];
            for i in 0..=m {
                let k = (i as f64 / m as f64).clamp(0.01, 0.99);
                s += &pipe(&paint, &[at(k, 0.15), at(k, 1.12)], 0.02, sides);
            }
            for (z, r) in [(1.12, 0.025), (0.66, 0.016)] {
                s += &pipe(&paint, &[at(0., z), at(1., z)], r, sides);
            }
        }
        s
    }

    /// One bay of the outer wall between two half piers.
    pub(super) fn industrial_facade(&mut self, s: &Span) -> Drawn {
        let [brick, clinker, concrete, frame, pane, metal, steel] = [
            "Brick", "Clinker", "Concrete", "Frame", "Pane", "Pipe", "Steel",
        ]
        .map(|r| self.mat(r));
        let l = s.length;
        let fine = self.q != Quality::Blockout;
        let passage = self.place.passage;
        let ground = s.low == 0.;
        let low = match (ground, self.place.raised) {
            (false, _) => s.low,
            (_, true) => -0.3,
            _ => -0.6,
        };
        let top = if self.place.covered {
            self.size[2] + 0.38
        } else {
            s.height
        };
        let mut out = Drawn::default();
        if top - low < 0.3 {
            return out;
        }
        let i = (s.at[0] / self.bay).round() as usize;
        let door = s.hole.filter(|_| s.door);
        let window = s.hole.filter(|_| !s.door);
        let deep = if passage { 0.08 } else { PIER };
        let pier = (0.085 * self.bay).clamp(0.14, 0.55).min(0.2 * l);
        // A plinth with a slanted edge.
        let base = if ground && self.place.z <= 0. {
            0.5
        } else {
            low + 0.02
        };
        let gap = door.map(|o| [o.mid - o.half - 0.12, o.mid + o.half + 0.12]);
        let around = gap.map_or(vec![[0., l]], |g| vec![[0., g[0]], [g[1], l]]);
        if base > low + 0.1 {
            for x in around.iter().filter(|x| x[1] - x[0] > 0.02) {
                let section = [
                    [-0.01, low],
                    [deep + 0.05, low],
                    [deep + 0.05, base - 0.06],
                    [deep - 0.02, base],
                    [-0.01, base],
                ];
                out.solid += &along_x(&concrete, *x, &section);
            }
        }
        // The cornice grows course by course.
        let tall = (0.09 * (top - base))
            .clamp(0.3, 0.75)
            .min(0.5 * (top - base));
        let crest = top - tall;
        let post = if passage { &steel } else { &brick };
        for x in [[0., pier], [l - pier, l]] {
            if gap.is_some_and(|g| x[0] < g[1] && g[0] < x[1]) {
                continue;
            }
            out.solid += &block(post, [x[0], -0.01, base - 0.01], [x[1], deep, crest]);
        }
        let steps = [(0., 0.4 * deep), (0.34, 0.8 * deep), (0.67, 1.2 * deep)];
        for (k, d) in steps {
            let mat = if k == 0.34 { &brick } else { &clinker };
            out.trim += &block(
                mat,
                [0., -0.01, crest + k * tall],
                [l, d + 0.02, crest + (k + 0.335) * tall],
            );
        }
        if fine && !passage {
            // Dentils below the last step.
            let n = (l / 0.36).round().max(2.);
            let step = l / n;
            out.trim += &format!(
                "  box {brick} {} {} repeat={n} by={}\n",
                show([0.5 * step, 0.5 * deep, crest - 0.09]),
                show([0.45 * step, deep, 0.2]),
                show([step, 0., 0.])
            );
        }
        if self.place.covered {
            out.trim += &along_x(
                &concrete,
                [0., l],
                &[
                    [-0.3, top - 0.02],
                    [1.2 * deep + 0.07, top - 0.02],
                    [1.2 * deep + 0.07, top + 0.06],
                    [-0.3, top + 0.1],
                ],
            );
        }
        let inner = [pier, l - pier];
        let wide = inner[1] - inner[0];
        if let Some(o) = window {
            // Clinker around the glazing, and a sill that sheds the rain.
            let w = (o.mid - o.half - inner[0]).min(0.16);
            if w > 0.05 {
                for x in [
                    [o.mid - o.half - w, o.mid - o.half],
                    [o.mid + o.half, o.mid + o.half + w],
                ] {
                    out.trim += &block(&clinker, [x[0], -0.01, o.sill], [x[1], 0.05, o.spring]);
                }
            }
            if o.rise == 0. {
                let k = (0.05 * self.size[2]).clamp(0.12, 0.45);
                let z = o.spring + k;
                if z + 0.25 < crest - 0.2 {
                    // Bricks on end above the lintel.
                    let x = [o.mid - o.half - w.max(0.), o.mid + o.half + w.max(0.)];
                    out.trim += &block(&clinker, [x[0], -0.01, z], [x[1], 0.05, z + 0.22]);
                }
            }
            out.trim += &along_x(
                &concrete,
                [o.mid - o.half - 0.14, o.mid + o.half + 0.14],
                &[
                    [-0.01, o.sill - 0.13],
                    [0.11, o.sill - 0.13],
                    [0.11, o.sill - 0.05],
                    [-0.01, o.sill + 0.008],
                ],
            );
        } else if door.is_none() && wide > 1.2 {
            // Blind glazing in every other bay of a wall without windows.
            let z = [
                (0.2 * s.height)
                    .clamp(0.95, 2.6)
                    .max(base + 0.3)
                    .max(s.low + 0.4)
                    .max(s.crest + 0.25),
                (0.78 * s.height).min(crest - 0.45),
            ];
            let zone = [inner[0] + 0.14 * wide, inner[1] - 0.14 * wide];
            if z[1] - z[0] > 0.7 && i % 2 == 0 && !passage {
                let o = Hole {
                    mid: 0.5 * (zone[0] + zone[1]),
                    half: 0.5 * (zone[1] - zone[0]),
                    sill: z[0],
                    spring: z[1],
                    rise: 0.,
                    point: 0.,
                };
                out.trim += &self.industrial_blind(o, [&clinker, &concrete, &frame, &pane]);
            } else if z[1] - z[0] > 0.7 && !passage {
                let r = 0.12;
                out.trim += &block(&clinker, [zone[0], -0.01, z[0]], [zone[1], 0.04, z[0] + r]);
                out.trim += &block(&clinker, [zone[0], -0.01, z[1] - r], [zone[1], 0.04, z[1]]);
                for x in [[zone[0], zone[0] + r], [zone[1] - r, zone[1]]] {
                    out.trim += &block(&clinker, [x[0], -0.01, z[0] + r], [x[1], 0.04, z[1] - r]);
                }
                if fine {
                    // A louvre for the air.
                    let (m, w) = (0.5 * (zone[0] + zone[1]), 0.3 * (zone[1] - zone[0]));
                    let v = [z[1] - 0.35 - 1.1 * w, z[1] - 0.35];
                    if v[0] > z[0] + 0.3 {
                        out.trim += &block(
                            &frame,
                            [m - w - 0.06, -0.01, v[0] - 0.06],
                            [m + w + 0.06, 0.07, v[1] + 0.06],
                        );
                        let n = ((v[1] - v[0]) / 0.13).round().clamp(3., 12.) as usize;
                        for i in 0..n {
                            let z = v[0] + (v[1] - v[0]) * (i as f64 + 0.5) / n as f64;
                            out.trim +=
                                &beam(&metal, [m - w, 0.09, z], [m + w, 0.09, z], 0.07, 0.03);
                        }
                    }
                }
            }
        }
        if fine && !passage && i % 3 == 1 && door.is_none() {
            // A downpipe beside the pier, with its hopper below the cornice.
            let (x, y, r) = (pier + 0.13, 0.14, 0.06);
            let z = [base.max(low).max(s.crest) + 0.1, crest - 0.24];
            let sides = self.q.pick(6, 10, 16);
            if z[1] - z[0] > 1. {
                out.trim += &pipe(&metal, &[[x, y, z[0]], [x, y, z[1]]], r, sides);
                out.trim += &block(
                    &metal,
                    [x - 0.13, 0.01, z[1]],
                    [x + 0.13, 0.27, z[1] + 0.22],
                );
                let n = ((z[1] - z[0]) / 2.).ceil() as usize;
                for i in 0..n {
                    let z = z[0] + (z[1] - z[0]) * (i as f64 + 0.4) / n as f64;
                    out.trim += &block(&frame, [x - 0.085, -0.01, z], [x + 0.085, 0.22, z + 0.05]);
                }
            }
        }
        if let Some(o) = door {
            out.trim += &self.industrial_entrance(o, l, crest);
        }
        out
    }
    /// Steel glazing before a closed wall. It looks like the real one.
    fn industrial_blind(&self, o: Hole, [clinker, concrete, frame, pane]: [&str; 4]) -> String {
        let [a, b] = [o.mid - o.half, o.mid + o.half];
        let z = [o.sill, o.spring];
        let mut s = block(pane, [a, -0.01, z[0]], [b, 0.015, z[1]]);
        for x in [[a - 0.16, a], [b, b + 0.16]] {
            s += &block(clinker, [x[0], -0.01, z[0]], [x[1], 0.09, z[1]]);
        }
        s += &block(
            concrete,
            [a - 0.2, -0.01, z[1]],
            [b + 0.2, 0.11, z[1] + 0.2],
        );
        let sill = [
            [-0.01, z[0] - 0.13],
            [0.16, z[0] - 0.13],
            [0.16, z[0] - 0.05],
            [-0.01, z[0]],
        ];
        s += &along_x(concrete, [a - 0.2, b + 0.2], &sill);
        let pane = (0.045 * self.size[2]).clamp(0.34, 0.95);
        let most = self.q.pick([3, 4], [7, 10], [12, 20]);
        let nx = (2. * o.half / pane).round().clamp(2., most[0] as f64) as usize;
        let nz = ((z[1] - z[0]) / (1.25 * pane))
            .round()
            .clamp(2., most[1] as f64) as usize;
        s += &self.bars(frame, o, [nx, nz], 0.03, [0., 0.04]);
        let leaves = [(nx / 4).clamp(1, 4) + 1, (nz / 5).clamp(1, 3) + 1];
        s += &self.bars(frame, o, leaves, 0.07, [0., 0.06]);
        s + &self.frame(frame, o, -0.07, 0.07, [0., 0.065])
    }
    /// A canopy on rods, lamps on both sides and posts against trucks.
    fn industrial_entrance(&self, o: Hole, l: f64, crest: f64) -> String {
        let [concrete, frame, steel, deck, paint, light] =
            ["Concrete", "Frame", "Steel", "Deck", "Paint", "Light"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let half = (o.half + 0.35).min(o.mid).min(l - o.mid);
        let top = o.top();
        let deep = (0.8 * o.half).clamp(1.1, 2.6);
        let [a, b] = [o.mid - half, o.mid + half];
        let mut s = String::new();
        // Concrete before the gate, almost level with the ground.
        s += &block(&concrete, [a, -0.01, -0.3], [b, deep, 0.015]);
        for x in [[a, o.mid - o.half - 0.11], [o.mid + o.half + 0.11, b]] {
            if x[1] - x[0] > 0.05 {
                s += &block(&concrete, [x[0], -0.01, 0.01], [x[1], PIER, 0.5]);
            }
        }
        let z = top + 0.36;
        if z + 0.3 > crest {
            return s;
        }
        let fall = 0.09 * deep;
        s += &along_x(
            &steel,
            [a, b],
            &[
                [-0.01, z - 0.1],
                [0.1, z - 0.1],
                [0.1, z + 0.12],
                [-0.01, z + 0.12],
            ],
        );
        s += &along_x(
            &deck,
            [a, b],
            &[
                [0., z],
                [deep, z - fall],
                [deep, z - fall + 0.05],
                [0., z + 0.05],
            ],
        );
        s += &block(
            &steel,
            [a - 0.02, deep - 0.02, z - fall - 0.1],
            [b + 0.02, deep + 0.05, z - fall + 0.1],
        );
        let n = (2. * half / 1.1).round().max(2.) as usize;
        for i in 0..=n {
            let x = a + 0.04 + (2. * half - 0.08) * i as f64 / n as f64;
            s += &beam(
                &steel,
                [x, 0., z - 0.05],
                [x, deep, z - fall - 0.05],
                0.05,
                0.1,
            );
        }
        let up = (z + 0.7 * deep).min(crest - 0.1);
        if up > z + 0.4 {
            for x in [a + 0.12, b - 0.12] {
                s += &pipe(
                    &frame,
                    &[[x, 0.05, up], [x, 0.86 * deep, z - fall + 0.08]],
                    0.022,
                    6,
                );
                s += &block(
                    &frame,
                    [x - 0.07, -0.01, up - 0.1],
                    [x + 0.07, 0.05, up + 0.1],
                );
            }
        }
        if fine {
            for k in [-0.5, 0.5] {
                let at = [o.mid + k * half, 0.6 * deep, z - 0.6 * fall - 0.2];
                let shade = [
                    [0.16, 0.],
                    [0.17, 0.02],
                    [0.05, 0.12],
                    [0.02, 0.2],
                    [0.02, 0.1],
                    [0.14, 0.],
                ];
                s += &lathe(&frame, at, &shade, 14);
                s += &format!(
                    "  orb {light} {} 0.05,0.05,0.05 sides=10\n",
                    show([at[0], at[1], at[2] + 0.04])
                );
            }
            for x in [a + 0.02, b - 0.02] {
                let y = deep + 0.25;
                s += &cylinder(&paint, [x, y, 0.35], 0.085, 1.3, 12, "");
                for z in [0.45, 0.75] {
                    s += &cylinder(&frame, [x, y, z], 0.089, 0.12, 12, "");
                }
            }
        }
        s
    }

    /// A pier at the outer corner, with plinth and cap.
    pub(super) fn industrial_corner(&mut self, s: &Span) -> Drawn {
        let [brick, clinker, concrete] = ["Brick", "Clinker", "Concrete"].map(|r| self.mat(r));
        let ground = s.low == 0. && self.place.z <= 0.;
        let low = match (s.low == 0., self.place.raised) {
            (false, _) => s.low,
            (_, true) => -0.3,
            _ => -0.6,
        };
        let covered = self.place.covered;
        let top = if covered {
            self.size[2] + 0.38
        } else {
            s.height
        };
        let (a, d) = (0.05 - s.thick, PIER + 0.05);
        let post = |mat: &str, d: f64, z: [f64; 2]| block(mat, [a, a, z[0]], [d, d, z[1]]);
        let mut out = Drawn::default();
        let base = if ground { 0.5 } else { low };
        if ground {
            out.solid += &post(&concrete, d + 0.05, [low, base - 0.03]);
        }
        let tall = (0.09 * (top - base))
            .clamp(0.3, 0.75)
            .min(0.5 * (top - base));
        out.solid += &post(&brick, d, [base - 0.04, top - tall]);
        for (k, e) in [(0., 0.02), (0.5, 0.07)] {
            out.trim += &post(
                &clinker,
                d + e,
                [top - (1. - k) * tall, top - (0.5 - k) * tall],
            );
        }
        if covered || self.roof == "pitched" {
            if covered {
                out.trim += &post(&concrete, d + 0.12, [top, top + 0.1]);
            }
            return out;
        }
        let z = self.industrial_edge();
        let back = -s.thick - 0.02;
        out.trim += &block(&brick, [back, back, top - 0.02], [d, d, z + 0.16]);
        let ring = |a: f64, d: f64, z: f64| ring4([[a, a, z], [d, a, z], [d, d, z], [a, d, z]]);
        let e = d + 0.09;
        out.trim += &loft(
            &concrete,
            &[
                ring(back - 0.05, e, z + 0.16),
                ring(back - 0.05, e, z + 0.26),
                ring(back + 0.12, e - 0.17, z + 0.38),
            ],
        );
        out
    }
    /// The upper edge of a parapet.
    fn industrial_edge(&self) -> f64 {
        let level = self.industrial_level();
        match self.roof {
            "beams" | "flat" => level + 0.42,
            "vault" => self.ends_top() + 0.2,
            _ => self.top + 0.1,
        }
    }

    /// Parapet and coping, a gutter below slopes, or the brick of a gable.
    pub(super) fn industrial_parapet(&mut self, s: &Span) -> Drawn {
        let [brick, clinker, concrete, metal, frame] =
            ["Brick", "Clinker", "Concrete", "Pipe", "Frame"].map(|r| self.mat(r));
        let (l, t) = (s.length, s.thick);
        let mut trim = String::new();
        let d = 1.2 * PIER;
        match self.roof {
            "open" => {}
            "pitched" if s.end => {
                let (top, rise) = (self.top, self.ceiling - self.top);
                let m = 0.5 * l;
                let cover = (0.01 * self.size[0]).clamp(0.08, 0.3);
                // The gable stands a little higher than the roof behind it.
                let up = cover + 0.16;
                // It goes on to a higher room beside it, like the roof.
                let [left, right] = self.leans_at(s.ends[1], top + rise + cover);
                let sides = if s.ends[1] {
                    [left, right]
                } else {
                    [right, left]
                };
                let low = sides.map(|z| z.map_or(top, |z| z - cover));
                let edge = |x: f64| {
                    let end = low[usize::from(x > m)];
                    end + (top + rise - end) * (1. - (x - m).abs() / m) + up
                };
                trim += &plate(
                    &brick,
                    &[
                        [0., top - 0.02],
                        [0., edge(0.)],
                        [m, edge(m)],
                        [l, edge(l)],
                        [l, top - 0.02],
                    ],
                    [-t - 0.02, 0.05],
                );
                for k in [-1., 1.] {
                    let p = |x: f64| [m + k * x, 0.5 * (0.1 - t), edge(m + k * x) + 0.03];
                    let more = if sides[usize::from(k > 0.)].is_some() {
                        -0.02
                    } else {
                        0.12
                    };
                    trim += &beam(&concrete, p(m + more), p(0.001), t + 0.24, 0.1);
                }
                trim += &block(
                    &concrete,
                    [m - 0.3, -t - 0.08, edge(m) - 0.1],
                    [m + 0.3, 0.18, edge(m) + 0.22],
                );
                let r = (0.24 * rise).clamp(0.2, 0.8);
                if rise > 0.9 {
                    let at = [m, 0.05, top + 0.42 * rise];
                    trim += &cylinder(&clinker, at, 1.3 * r, 0.12, 20, " angle=90,0,0");
                    trim += &cylinder(&frame, at, r, 0.16, 20, " angle=90,0,0");
                    for i in 0..5 {
                        let z = at[2] + r * (0.36 * i as f64 - 0.72);
                        let w = (r * r - (z - at[2]) * (z - at[2])).max(0.).sqrt() * 0.9;
                        trim += &beam(&metal, [m - w, 0.14, z], [m + w, 0.14, z], 0.05, 0.03);
                    }
                }
            }
            "pitched" => {
                // A half round gutter would hide, so it hangs below the edge.
                let slope = (self.ceiling - self.top) / (self.half[0] + t);
                let eave = (0.03 * self.size[0] + 0.15).min(self.overhang);
                let z = self.top - slope * eave;
                trim += &pipe(
                    &metal,
                    &[[0., eave + 0.05, z], [l, eave + 0.05, z]],
                    0.08,
                    self.q.pick(6, 10, 14),
                );
            }
            "vault" if !s.end => {
                trim += &block(
                    &concrete,
                    [0., -t, s.height - 0.02],
                    [l, d + 0.05, s.height + 0.1],
                );
            }
            _ => {
                let z = self.industrial_edge();
                let shed = self.industrial_shed() && !s.end;
                let z = if shed {
                    self.industrial_level() - 0.02
                } else {
                    z
                };
                let back = -t.min(0.42);
                trim += &block(&brick, [0., back, s.height - 0.02], [l, d + 0.02, z]);
                trim += &along_x(
                    &concrete,
                    [0., l],
                    &[
                        [back - 0.05, z],
                        [d + 0.1, z],
                        [d + 0.1, z + 0.07],
                        [back - 0.05, z + 0.12],
                    ],
                );
            }
        }
        Drawn {
            solid: String::new(),
            trim,
        }
    }

    /// The roof of one bay: a saw tooth, a flat roof with a skylight, folded
    /// sheets on slopes, or a barrel with seams.
    pub(super) fn industrial_roof(&mut self, s: &Span) -> Drawn {
        let [felt, deck, frame, pane, metal, brick] =
            ["Felt", "Deck", "Frame", "Pane", "Pipe", "Brick"].map(|r| self.mat(r));
        let l = s.length;
        let out = self.half[0] + self.thick;
        let fine = self.q != Quality::Blockout;
        let sides = self.q.pick(8, 14, 22);
        let (first, last) = (s.at[0] < 1e-3, s.at[0] + l > s.at[1] - 1e-3);
        let i = (s.at[0] / l).round() as usize;
        let mut t = String::new();
        let z = self.industrial_level();
        match self.roof {
            "open" => return Drawn::default(),
            "pitched" => {
                let rise = self.ceiling - self.top;
                let cover = (0.01 * self.size[0]).clamp(0.08, 0.3);
                let eave = (0.03 * self.size[0] + 0.15).min(self.overhang);
                let slope = rise / out;
                let n = (l / 0.5).round().max(1.) as usize;
                let ridge = self.top + rise + cover;
                let leans = self.leans(s, ridge);
                let free = |k: f64, y: [f64; 2]| !leans.iter().any(|o| o.covers(k, y));
                let [y0, y1] = self.over_ends(s);
                for o in &leans {
                    let under = [[0., ridge], [out, self.top + cover]];
                    t += &self.lean_body([&brick, &deck], o, &under);
                    t += &self.industrial_lean(o);
                }
                // The last strip of the roof lies on the wall below a higher room.
                for [a, b] in [[y0, 0.], [l, y1]].into_iter().filter(|y| y[1] > y[0]) {
                    for k in [-1., 1.].into_iter().filter(|k| free(*k, [a, b])) {
                        let p = |x: f64, z: f64| [k * x, self.top + rise - slope * x + z];
                        let e = out + eave - 0.01;
                        let line = [p(e, 0.), p(0., 0.), p(0., cover), p(e, cover)];
                        t += &plate(&deck, &line, [a, b]);
                    }
                }
                for i in 0..n {
                    let y = l * (i as f64 + 0.5) / n as f64;
                    for k in [-1., 1.].into_iter().filter(|k| free(*k, [y; 2])) {
                        let p = |x: f64| [k * x, y, self.top + rise - slope * x + cover + 0.02];
                        t += &beam(&deck, p(out + eave - 0.01), p(0.), 0.05, 0.07);
                    }
                }
                if self.leans_anywhere(ridge) {
                    // Only a cap where the roof goes on to a wall.
                    t += &beam(
                        &frame,
                        [0., y0, ridge + 0.05],
                        [0., y1, ridge + 0.05],
                        0.36,
                        0.1,
                    );
                    return self.industrial_top(s, t, z);
                }
                // A raised ridge lets the hot air out.
                let w = (0.06 * self.size[0]).clamp(0.25, 1.4);
                let z = self.top + rise + cover;
                let h = 0.9 * w;
                for k in [-1., 1.] {
                    t += &block(
                        &frame,
                        [k * w - 0.03, y0, z - slope * w - 0.05],
                        [k * w + 0.03, y1, z + h],
                    );
                    if fine {
                        for i in 0..3 {
                            let z = z + h * (0.15 + 0.28 * i as f64);
                            t += &beam(
                                &metal,
                                [k * (w + 0.06), y0, z],
                                [k * (w + 0.06), y1, z],
                                0.08,
                                0.03,
                            );
                        }
                    }
                }
                let ring = |y: f64| {
                    vec![
                        [-1.3 * w, y, z + h - 0.06],
                        [1.3 * w, y, z + h - 0.06],
                        [0., y, z + h + 0.32 * w],
                    ]
                };
                t += &loft(&deck, &[ring(y0), ring(y1)]);
                for (y, on) in [(y0, first), (y1, last)] {
                    if on {
                        t += &block(
                            &frame,
                            [-w, y - 0.03, z - slope * w - 0.05],
                            [w, y + 0.03, z + h],
                        );
                    }
                }
            }
            "vault" => {
                let e = self.thick.min(0.6);
                let n = self.q.pick(8, 14, 20);
                let (half, top, rise) = (self.half[0] + e, self.top, self.rise + e);
                let at = |i: usize, k: f64, y: f64| {
                    let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
                    [-(half + k) * b, y, top + (rise + k) * a]
                };
                let m = (l / 1.2).round().max(1.) as usize;
                for j in 0..m {
                    let y = l * (j as f64 + 0.5) / m as f64;
                    let rings: Vec<_> = (0..=n)
                        .map(|i| {
                            let y = [y - 0.03, y + 0.03];
                            ring4([
                                at(i, -0.02, y[0]),
                                at(i, -0.02, y[1]),
                                at(i, 0.07, y[1]),
                                at(i, 0.07, y[0]),
                            ])
                        })
                        .collect();
                    t += &loft(&metal, &rings);
                }
                let under: Vec<_> = (n / 2..=n).map(|i| at(i, 0., 0.)).collect();
                let under: Vec<_> = under.iter().map(|p| [p[0].max(0.), p[2]]).collect();
                for o in self.leans(s, top + rise + 0.08) {
                    t += &self.lean_body([&brick, &deck], &o, &under);
                    t += &self.industrial_lean(&o);
                }
            }
            _ if self.industrial_shed() => t += &self.industrial_tooth(l, z, first),
            _ => {
                t += &block(&felt, [-out + 0.02, 0., z - 0.1], [out - 0.02, l, z]);
                let half = self.half[0] - 0.4;
                if fine && half > 1. && l > 1.6 && !self.place.passage {
                    if i % 2 == 0 {
                        // A low skylight across the middle.
                        let (w, d) = ((0.55 * half).min(2.4), (0.3 * l).min(1.1));
                        let y = 0.5 * l;
                        t += &block(
                            &frame,
                            [-w - 0.08, y - d - 0.08, z - 0.02],
                            [w + 0.08, y + d + 0.08, z + 0.3],
                        );
                        let ring = |x: f64| {
                            vec![
                                [x, y - d, z + 0.29],
                                [x, y + d, z + 0.29],
                                [x, y, z + 0.29 + 0.55 * d],
                            ]
                        };
                        t += &loft(&pane, &[ring(-w), ring(w)]);
                        let n = (2. * w / 0.55).round().max(2.) as usize;
                        for i in 0..=n {
                            let x = -w + 2. * w * i as f64 / n as f64;
                            for k in [-1., 1.] {
                                t += &beam(
                                    &frame,
                                    [x, y + k * d, z + 0.3],
                                    [x, y, z + 0.31 + 0.55 * d],
                                    0.045,
                                    0.05,
                                );
                            }
                        }
                        t += &block(
                            &frame,
                            [-w - 0.03, y - 0.05, z + 0.26 + 0.55 * d],
                            [w + 0.03, y + 0.05, z + 0.34 + 0.55 * d],
                        );
                    } else {
                        t += &self.industrial_vents(
                            [0.5 * half, 0.5 * l, z],
                            (0.22 * half).clamp(0.22, 0.5),
                            sides,
                        );
                    }
                }
            }
        }
        self.industrial_top(s, t, z)
    }
    /// Seams on a roof up to a higher wall, and a strip of metal along it.
    fn industrial_lean(&self, o: &Lean) -> String {
        let [deck, frame] = ["Deck", "Frame"].map(|r| self.mat(r));
        let out = self.half[0] + self.thick;
        let [y0, y1] = o.y;
        let n = ((y1 - y0) / 0.5).round().max(1.) as usize;
        let mut t = String::new();
        for i in 0..n {
            let y = y0 + (y1 - y0) * (i as f64 + 0.5) / n as f64;
            let [a, b] = o.z.map(|z| z + 0.02);
            t += &beam(&deck, [0., y, a], [o.side * (out - 0.02), y, b], 0.05, 0.07);
        }
        let x = [out - 0.24, out - 0.01].map(|x| o.side * x);
        t + &block(
            &frame,
            [x[0].min(x[1]), y0, o.z[1] - 0.05],
            [x[0].max(x[1]), y1, o.z[1] + 0.16],
        )
    }
    /// What stands on the roof of a bay whose parts so far are `t`.
    fn industrial_top(&self, s: &Span, mut t: String, z: f64) -> Drawn {
        let l = s.length;
        let out = self.half[0] + self.thick;
        let fine = self.q != Quality::Blockout;
        let sides = self.q.pick(8, 14, 22);
        let last = s.at[0] + l > s.at[1] - 1e-3;
        let i = (s.at[0] / l).round() as usize;
        // One stack per hall of some size.
        let area = self.size[0] * self.size[1];
        if last && area >= 120. && !self.place.passage && l > 1.5 {
            // Its foot follows the roof, so that nothing shows in the room.
            let (roof, ceiling, top) = (self.roof, self.ceiling, self.top);
            let (e, rise) = (self.thick.min(0.6), self.rise);
            let half = self.half[0] + e;
            let skin = |x: f64| match roof {
                "pitched" => ceiling - (ceiling - top) * x.abs() / out + 0.03,
                "vault" => {
                    let k = (x / half).clamp(-1., 1.);
                    top + (rise + e) * libm::sqrt(1. - k * k) - 0.12
                }
                _ => z - 0.09,
            };
            let at = [-0.62 * self.half[0], 0.45 * l, z - 0.3];
            t += &self.industrial_stack(at, &skin, sides);
        } else if fine && self.industrial_shed() && i % 2 == 1 {
            let x = 0.55 * self.half[0];
            let rise = self.industrial_rise(l);
            t += &self.industrial_vents(
                [x, 0.62 * l, z + 0.3 * rise],
                (0.05 * self.size[0]).clamp(0.24, 0.6),
                sides,
            );
        }
        Drawn {
            solid: String::new(),
            trim: t,
        }
    }
    fn industrial_rise(&self, l: f64) -> f64 {
        (0.46 * l).clamp(0.9, 3.)
    }
    /// Glass towards the front, then a slope of folded sheets down to the
    /// next tooth. Brick closes both sides.
    fn industrial_tooth(&self, l: f64, z: f64, first: bool) -> String {
        let [brick, concrete, felt, deck, frame, pane] =
            ["Brick", "Concrete", "Felt", "Deck", "Frame", "Pane"].map(|r| self.mat(r));
        let fine = self.q != Quality::Blockout;
        let out = self.half[0] + self.thick;
        let rise = self.industrial_rise(l);
        let (foot, lean) = (0.3_f64.min(0.3 * rise), 0.12 * rise);
        let start = if first { 0.25 } else { 0.12 };
        let (y0, y1) = (start, start + lean);
        let high = z + rise;
        let mut t = block(&felt, [-out + 0.02, 0., z - 0.1], [out - 0.02, l, z]);
        let wall = 0.3;
        let end = out - wall;
        // The slope, with a gutter before the next tooth.
        let low = z + 0.12;
        t += &along_x(
            &deck,
            [-end, end],
            &[
                [y1, high - 0.14],
                [y1, high],
                [l, low],
                [l, z - 0.02],
                [l - 0.2, z - 0.02],
            ],
        );
        let n = (2. * end / if fine { 0.55 } else { 2. }).round().max(2.) as usize;
        for i in 0..=n {
            let x = (-end + 2. * end * i as f64 / n as f64).clamp(-end + 0.03, end - 0.03);
            t += &beam(&deck, [x, y1, high + 0.02], [x, l, low + 0.02], 0.05, 0.08);
        }
        // The glazing leans back on a low wall.
        t += &block(
            &concrete,
            [-end, y0 - 0.06, z - 0.02],
            [end, y0 + 0.1, z + foot],
        );
        let at = |k: f64| [y0 + 0.04 + (y1 - y0) * k, z + foot + (rise - foot) * k];
        let [[a, b], [c, d]] = [at(0.), at(1.)];
        t += &along_x(
            &pane,
            [-end, end],
            &[[a, b - 0.01], [c, d], [c + 0.1, d], [a + 0.1, b - 0.01]],
        );
        let bars = (2. * end / if fine { 0.6 } else { 1.6 }).round().max(2.) as usize;
        for i in 0..=bars {
            let x = (-end + 2. * end * i as f64 / bars as f64).clamp(-end + 0.03, end - 0.03);
            let w = if i % 4 == 0 { 0.09 } else { 0.04 };
            t += &beam(&frame, [x, a - 0.01, b], [x, c - 0.01, d], w, 0.06);
        }
        for k in [0.02, 0.5, 0.98] {
            let [y, z] = at(k);
            t += &beam(&frame, [-end, y - 0.02, z], [end, y - 0.02, z], 0.07, 0.07);
        }
        t += &block(
            &frame,
            [-end, y1 - 0.06, high - 0.03],
            [end, y1 + 0.16, high + 0.06],
        );
        // Both ends follow the line of the tooth and cover its edges.
        let up = 0.2;
        for x in [[-out, -end], [end, out]] {
            let line = [
                [0., z - 0.1],
                [0., z + 0.1],
                [y0 - 0.1, z + 0.14],
                [y1 - 0.1, high + up],
                [y1 + 0.14, high + up],
                [l, low + up],
                [l, z - 0.1],
            ];
            // Three convex pieces.
            let part = |p: &[[f64; 2]]| along_x(&brick, x, p);
            t += &part(&[line[0], line[1], line[2], [y0 - 0.1, z - 0.1]]);
            t += &part(&[
                [y0 - 0.1, z - 0.1],
                line[2],
                line[3],
                line[4],
                [y1 + 0.14, z - 0.1],
            ]);
            t += &part(&[[y1 + 0.14, z - 0.1], line[4], line[5], line[6]]);
            let m = 0.5 * (x[0] + x[1]);
            let cap = |p: [f64; 2], q: [f64; 2]| {
                beam(
                    &concrete,
                    [m, p[0], p[1] + 0.03],
                    [m, q[0], q[1] + 0.03],
                    wall + 0.12,
                    0.08,
                )
            };
            t += &cap(line[2], line[3]);
            t += &cap([y1 - 0.14, high + up], [y1 + 0.18, high + up]);
            t += &cap(line[4], line[5]);
        }
        t
    }
    /// Two round ventilators.
    fn industrial_vents(&self, [x, y, z]: [f64; 3], r: f64, sides: usize) -> String {
        let [metal, frame] = ["Pipe", "Frame"].map(|r| self.mat(r));
        let hat = [
            [1., -1.],
            [1., 1.1],
            [1.12, 1.1],
            [1.12, 1.25],
            [0.8, 1.3],
            [0.8, 1.6],
            [1.5, 1.6],
            [1.5, 1.72],
            [0.5, 2.15],
            [0.03, 2.2],
            [0.03, -1.],
        ];
        let mut t = String::new();
        for x in [-x, x] {
            t += &lathe(&metal, [x, y, z], &hat.map(|[a, b]| [a * r, b * r]), sides);
            t += &block(
                &frame,
                [x - 1.25 * r, y - 1.25 * r, z - r],
                [x + 1.25 * r, y + 1.25 * r, z + 0.25 * r],
            );
        }
        t
    }
    /// A round stack of brick with iron hoops on a square base.
    fn industrial_stack(
        &self,
        [x, y, z]: [f64; 3],
        skin: &dyn Fn(f64) -> f64,
        sides: usize,
    ) -> String {
        let [brick, clinker, concrete, frame] =
            ["Brick", "Clinker", "Concrete", "Frame"].map(|r| self.mat(r));
        let r = (0.055 * self.size[0]).clamp(0.5, 1.2);
        let high = (1.5 * self.size[2] + 3.).clamp(7.5, 24.);
        let foot = self.industrial_rise(self.bay) + 1.;
        let w = 1.35 * r;
        let side = |x: f64| {
            vec![
                [x, y - w, skin(x)],
                [x, y + w, skin(x)],
                [x, y + w, z + foot],
                [x, y - w, z + foot],
            ]
        };
        let mut t = loft(&brick, &[side(x - w), side(x + w)]);
        t += &block(
            &concrete,
            [x - 1.5 * r, y - 1.5 * r, z + foot],
            [x + 1.5 * r, y + 1.5 * r, z + foot + 0.16],
        );
        let at = |k: f64| r * (1.14 - 0.36 * k);
        let up = |k: f64| foot + 0.1 + (high - foot) * k;
        let n = sides + 4;
        t += &lathe(
            &brick,
            [x, y, z],
            &[
                [0.03, up(0.)],
                [at(0.), up(0.)],
                [at(1.), up(1.)],
                [0.03, up(1.)],
            ],
            n,
        );
        for k in [0.2, 0.4, 0.6, 0.8] {
            t += &cylinder(&frame, [x, y, z + up(k)], at(k) + 0.025, 0.09, n, "");
        }
        // The crown corbels out below a dark mouth.
        let e = at(1.);
        let crown = [
            [e - 0.02, high - 0.9],
            [1.14 * e, high - 0.7],
            [1.14 * e, high - 0.45],
            [1.28 * e, high - 0.3],
            [1.28 * e, high],
            [0.8 * e, high + 0.06],
            [0.76 * e, high - 0.9],
        ];
        t += &lathe(&clinker, [x, y, z + 0.1], &crown, n);
        t + &cylinder(&frame, [x, y, z + high + 0.02], 0.82 * e, 0.1, n, "")
    }
}
