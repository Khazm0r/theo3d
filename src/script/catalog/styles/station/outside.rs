//! The hull of a station: doorways between its modules, and plates over dark
//! ribs on all sides, so that it can also float without any ground.
use super::super::leans::Lean;
use super::super::openings::{Drawn, Span};
use super::*;

/// Upwards from a level surface, and downwards.
const UP: Field = Field {
    o: [0.; 3],
    u: [1., 0., 0.],
    v: [0., 1., 0.],
};
const DOWN: Field = Field {
    o: [0.; 3],
    u: [1., 0., 0.],
    v: [0., -1., 0.],
};
/// The outer face of a wall. U runs from its end at `l` back to the start.
fn outer(l: f64) -> Field {
    Field {
        o: [l, 0., 0.],
        u: [-1., 0., 0.],
        v: [0., 0., 1.],
    }
}
/// The arch of a doorway, which a room of another style may have chosen.
fn shape(o: Hole) -> &'static str {
    if o.rise == 0. {
        "flat"
    } else if o.point > 0. {
        "pointed"
    } else {
        "round"
    }
}

/// Measures of the hull that all parts of a room share.
struct Skin {
    /// How far the plates stand out, and half the width of a rib.
    deep: f64,
    rib: f64,
    /// The hull starts below the floor. The roof lies above the walls.
    low: f64,
    roof: f64,
    /// The slanted edge of the roof reaches this far inwards.
    lean: f64,
}

impl Kit<'_> {
    fn station_skin(&self) -> Skin {
        let t = self.thick;
        let roof = match self.roof {
            "flat" | "beams" => self.top + (0.025 * self.size[0]).clamp(0.2, 0.8),
            "vault" => self.ends_top() + 0.2,
            _ => self.top,
        };
        let deep = (0.03 * self.size[2]).clamp(0.14, 0.34);
        Skin {
            deep: if self.place.passage { 0.12 } else { deep },
            rib: (0.055 * self.bay).clamp(0.07, 0.3),
            low: if self.place.raised { -0.3 } else { -0.6 },
            roof,
            // The crown of a vault begins right behind the wall.
            lean: if self.roof == "vault" {
                0.6 * t
            } else {
                t + 0.15
            },
        }
    }
    /// Other random plates for every third bay.
    fn station_vary(&mut self, s: &Span) {
        let i = (s.at[0] / self.bay).round().max(0.) as usize;
        for _ in 0..i % 3 {
            self.rng.unit();
        }
    }

    /// A doorway in the frame of the entrance, with parked leaves. The rest
    /// of an end wall carries screens and plates, a side wall its slants.
    pub(super) fn station_doorway(&mut self, s: &Span) -> Drawn {
        let h = self.station_hull();
        let (l, t) = (s.length, s.thick);
        let n = self.q.pick(3, 6, 10);
        let port = s.hole.map(|o| Port::new(o, shape(o), true, n));
        let first = if s.end { 0.05 } else { h.recess + 0.06 };
        let mut solid = match port {
            Some(p) => p.wall(&h.frame, l, s.height, [first, t]),
            None => block(&h.frame, [0., first, 0.], [l, t, s.height]),
        };
        let (mut trim, mut rim, mut out) = (String::new(), 0., 0.);
        if let Some(p) = port {
            let room = (p.mid - p.half).min(l - p.mid - p.half);
            rim = (0.26 * p.half)
                .clamp(0.12, 0.5)
                .min(0.6 * (h.ceiling - p.top).max(0.12))
                .min(0.8 * room.max(0.1));
            out = (0.4 * rim).clamp(0.06, 0.2);
            let line = Port { low: -0.01, ..p }.line();
            // Outdoors the frame of the airlock begins there.
            let back = if s.outside { -t - 0.03 } else { -t };
            trim += &self.station_portal(&line, [rim, out, back], &h);
            let [a, b] = [p.mid - p.half, p.mid + p.half];
            solid += &block(&h.frame, [a - 0.02, 0., -0.1], [b + 0.02, t, 0.]);
            for y in [[0.06, 0.12], [t - 0.12, t - 0.06]] {
                trim += &block(&h.accent, [a, y[0], -0.02], [b, y[1], 0.004]);
            }
        }
        if let (Some(p), Some([a, b, high])) = (port, s.way) {
            // The back of the wall closes a passage, so it gets plates too.
            let f = Field {
                o: [l, t + 0.05, 0.],
                ..outer(l)
            };
            let p = Port {
                mid: l - p.mid,
                ..p
            };
            let w = (0.2 * p.half).min(0.8 * (high - p.top).max(0.1));
            let line = Port { low: -0.01, ..p }.line();
            let ring = [
                [-0.02, -0.08],
                [-0.02, 0.05],
                [0.4 * w, 0.08],
                [w, 0.05],
                [w, -0.08],
            ];
            trim += &f.mould(&h.frame, &line, &ring, false);
            trim += &f.mould(
                &h.light,
                &line,
                &bar([0.36 * w, 0.52 * w], [0.05, 0.085]),
                false,
            );
            let gap = [p.mid - p.half - w, p.mid + p.half + w];
            let size = [0.9, 0.34 * high];
            for u in [[l - b, gap[0]], [gap[1], l - a]] {
                trim += &self.station_tiles(&f, u, [0., high], size, &h);
            }
            trim += &self.station_tiles(&f, gap, [p.top + w, high], size, &h);
            trim += &self.station_corners(&f, p, gap, [0., p.top + w], &h);
        }
        let gap = port.map(|p| [p.mid - p.half - rim, p.mid + p.half + rim]);
        trim += &if s.end {
            self.station_end_plates(s, port.zip(gap), [rim, out], &h)
        } else {
            self.station_side_plates(s, port.zip(gap), &mut solid, &h)
        };
        Drawn { solid, trim }
    }
    fn station_end_plates(
        &mut self,
        s: &Span,
        port: Option<(Port, Flat)>,
        [rim, out]: Flat,
        h: &Hull,
    ) -> String {
        let f = UPRIGHT;
        let flat = matches!(self.roof, "flat" | "beams");
        let under = 0.95 * h.proud;
        let high = h.ceiling.min(self.ends_top()) - if flat { under } else { 0. };
        let side = self.thick - h.recess + under;
        let all = [side, s.length - side];
        let mut t = String::new();
        if self.roof == "vault" {
            t += &self.station_spandrels(self.ends_top() + 0.09, h);
        }
        let size = [
            (0.16 * self.size[0]).clamp(0.6, 2.4),
            (0.24 * high).clamp(0.6, 1.8),
        ];
        let Some((p, gap)) = port else {
            return t + &self.station_board(all, high, size, h);
        };
        // Open leaves need a place on both sides.
        let room = (gap[0] - all[0]).min(all[1] - gap[1]) + rim;
        let slide = room.min(0.85 * p.half);
        if h.fine && slide > 2.4 * rim {
            let line = Port { low: -0.01, ..p }.line();
            t += &self.station_leaves(p, &line, [rim, out, slide], true, h);
        }
        let above = [p.top + rim, high];
        // A sign over the frame shows from afar where the way goes on.
        let sign = 0.3_f64.min(0.4 * (above[1] - above[0]));
        let mut low = above[0];
        if h.fine && sign > 0.1 {
            let v = [low + 0.3 * h.joint, low + sign];
            t += &f.plate(&h.accent, &tile(gap, v, [0.; 4]), [-0.05, 0.01], h.bevel);
            let v = [low + 0.42 * sign, low + 0.58 * sign];
            let u = [gap[0] + 0.2, gap[1] - 0.2];
            t += &f.strip(&h.light, u, v, [0., 0.02]);
            low += sign;
        }
        t += &self.station_tiles(&f, gap, [low, high], size, h);
        t += &self.station_corners(&f, p, gap, [0., p.top + rim], h);
        for u in [[all[0], gap[0]], [gap[1], all[1]]] {
            // Behind a leaf the plates stay flat.
            let k = if slide > 2.4 * rim { slide - rim } else { 0. };
            let (leaf, rest) = if u[1] == gap[0] {
                ([u[1] - k, u[1]], [u[0], u[1] - k])
            } else {
                ([u[0], u[0] + k], [u[0] + k, u[1]])
            };
            if k > 0. {
                let line = shift(
                    &tile(leaf, [h.toe, above[0]], [0.; 4]),
                    -0.5 * h.joint,
                    true,
                );
                t += &f.plate(&h.shade, &line, [-0.05, 0.], h.bevel);
                t += &self.station_tiles(&f, leaf, above, size, h);
            }
            t += &self.station_board(rest, high, size, h);
        }
        t
    }
    /// Plates of an end wall, around a large screen where there is room.
    fn station_board(&mut self, u: Flat, high: f64, size: Flat, h: &Hull) -> String {
        let f = UPRIGHT;
        let wide = u[1] - u[0];
        let mut t = String::new();
        if wide < 0.1 {
            return t;
        }
        let w = (0.8 * wide).min(0.42 * high).min(4.);
        let tall = 0.56 * w;
        if !h.fine || w < 1. || high < 1.3 + tall {
            return self.station_tiles(&f, u, [h.toe, high], size, h);
        }
        let mid = 0.5 * (u[0] + u[1]);
        let inner = [mid - 0.5 * w - 0.1, mid + 0.5 * w + 0.1];
        let (low, top) = (0.95, 1.25 + tall);
        for u in [[u[0], inner[0]], [inner[1], u[1]]] {
            t += &self.station_tiles(&f, u, [h.toe, high], size, h);
        }
        t += &self.station_tiles(&f, inner, [top, high], size, h);
        let line = shift(&tile(inner, [h.toe, top], [0.; 4]), -0.5 * h.joint, true);
        t += &f.plate(&h.shade, &line, [-0.05, 0.], h.bevel);
        t += &self.station_screen(
            &f,
            [mid - 0.5 * w, mid + 0.5 * w],
            [1.12, 1.12 + tall],
            w > 1.8,
            h,
        );
        t += &f.strip(
            &h.accent,
            [inner[0] + 0.1, inner[1] - 0.1],
            [low, low + 0.05],
            [0., 0.012],
        );
        let slots = [mid - 0.42 * w, mid + 0.42 * w];
        t + &self.station_slots(&f, slots, [h.toe + 0.12, low - 0.12], h)
    }
    /// Foot, plates and slant of a side wall beside and above a doorway.
    fn station_side_plates(
        &mut self,
        s: &Span,
        port: Option<(Port, Flat)>,
        solid: &mut String,
        h: &Hull,
    ) -> String {
        let l = s.length;
        let wall = UPRIGHT.raised(-h.recess);
        let toe = UPRIGHT.raised(h.reach - 0.07);
        let (foot, up) = Field::slope([-h.reach, h.toe], [h.recess, h.foot]);
        let clear = self.bay - 2. * h.rib;
        let size = [
            (0.4 * clear).clamp(0.5, 2.),
            (0.3 * (h.neck - h.foot)).clamp(0.4, 2.),
        ];
        let mut t = String::new();
        let sides = port.map_or(vec![[0., l]], |(_, g)| vec![[0., g[0]], [g[1], l]]);
        for u in sides {
            if u[1] - u[0] < 0.03 {
                continue;
            }
            *solid += &self.station_foot(u, h);
            t += &self.station_tiles(&foot, u, [0., up - 0.5 * h.joint], [0.5 * clear, up], h);
            for (mat, k, d) in [
                (&h.soft, [0.25, 0.8], 0.006),
                (&h.light, [0.4, 0.65], 0.012),
            ] {
                t += &toe.inlay(mat, u, k.map(|k| k * h.toe), [-0.03, d]);
            }
            t += &self.station_tiles(&wall, u, [h.foot, h.neck], size, h);
        }
        if let Some((p, gap)) = port {
            let low = p.top + 0.5 * (gap[1] - gap[0]) - p.half;
            t += &self.station_tiles(&wall, gap, [low, h.neck], size, h);
            t += &self.station_corners(&wall, p, gap, [0., low], h);
        }
        if matches!(self.roof, "flat" | "beams" | "vault") {
            t += &self.station_slant([0., l], [0., l], 0.5 * clear, h);
        }
        t
    }

    /// Posts and thin rods over a line of light.
    pub(super) fn station_rail(&self, l: f64) -> String {
        let h = self.station_hull();
        let n = (l / 1.1).ceil().max(1.) as usize;
        let mut s = block(&h.frame, [-0.05, -0.05, -0.015], [l + 0.05, 0.05, 0.1]);
        s += &block(&h.light, [0., -0.054, 0.045], [l, 0.054, 0.065]);
        let x = |i: usize| l * i as f64 / n as f64;
        for i in 0..=n {
            let x = x(i);
            s += &block(&h.panel, [x - 0.045, -0.04, 0.08], [x + 0.045, 0.04, 0.95]);
        }
        for i in 0..n {
            let [a, b] = [x(i) + 0.085, x(i + 1) - 0.085];
            if b - a > 0.05 {
                for z in [0.26, 0.42, 0.58, 0.74] {
                    let line = [[a - 0.05, 0., z], [b + 0.05, 0., z]];
                    s += &pipe(&h.metal, &line, 0.012, 6);
                }
            }
        }
        s += &block(&h.accent, [-0.045, -0.03, 0.9], [l + 0.045, 0.03, 0.94]);
        s + &loft(
            &h.metal,
            &[-0.06, l + 0.06].map(|x| {
                let line = [
                    [-0.045, 0.94],
                    [0.045, 0.94],
                    [0.045, 0.97],
                    [0.025, 0.995],
                    [-0.025, 0.995],
                    [-0.045, 0.97],
                ];
                line.map(|[y, z]| [x, y, z]).to_vec()
            }),
        )
    }
    /// Pale cheeks beside the steps, with light on every edge.
    pub(super) fn station_steps_trim(&self, [w, run, rise]: [f64; 3], n: usize) -> String {
        let h = self.station_hull();
        let (tread, step) = (run / n as f64, rise / n as f64);
        let mut s = String::new();
        let up = rise / run;
        for x in [-0.07, w + 0.01] {
            let ring = |x: f64| {
                [
                    [-0.1, 0.],
                    [-0.1, 0.24],
                    [run, rise + 0.26],
                    [run, rise - 0.24],
                    [0.24 / up, 0.],
                ]
                .map(|[y, z]| [x, y, z])
                .to_vec()
            };
            s += &loft(&h.panel, &[ring(x), ring(x + 0.06)]);
        }
        for i in 0..n {
            let (y, z) = (i as f64 * tread, (i as f64 + 1.) * step);
            s += &block(
                &h.light,
                [0.04, y - 0.026, z - 0.028],
                [w - 0.04, y + 0.01, z - 0.012],
            );
        }
        s
    }

    /// Hull plates between two ribs, over a slanted skirt and below a band.
    pub(super) fn station_facade(&mut self, s: &Span) -> Drawn {
        self.station_vary(s);
        let (h, k) = (self.station_hull(), self.station_skin());
        let (l, d) = (s.length, k.deep);
        let f = outer(l);
        let pitched = self.roof == "pitched" && !s.end;
        // A pitched roof hangs over the wall, a storey above needs a cover.
        let top = if self.place.covered {
            // The edge of a terrace, where the upper rooms are smaller.
            self.size[2] + 0.42
        } else {
            s.height - if pitched { 0.4 * d + 0.12 } else { 0. }
        };
        let ground = s.low == 0.;
        let low = if ground { k.low } else { s.low };
        let mut out = Drawn::default();
        if top - low < 0.25 {
            return out;
        }
        let hole = s.hole.map(|o| Hole {
            mid: l - o.mid,
            ..o
        });
        let door = hole.filter(|_| s.door);
        // The skirt draws in towards the keel.
        let skirt = if ground { 0.34 - k.low } else { 0.12 };
        let foot = low + skirt.min(0.4 * (top - low));
        let band = top - (0.09 * (top - foot)).clamp(0.12, 0.6);
        let field = f.raised(d);
        let line = 0.05 * (band - foot).clamp(0.8, 1.6);
        let rows = [foot + line, band - line];
        let ends = [k.rib, l - k.rib];
        let mut spans = vec![[0., l]];
        if let Some(o) = door {
            let a = o.half + 0.05;
            spans = vec![[0., o.mid - a], [o.mid + a, l]];
        }
        let section = [
            [low, -0.01],
            [low, if ground { 0.2 * d } else { d }],
            [foot, d],
            [foot, -0.01],
        ];
        let window = hole.filter(|_| !s.door).map(|o| {
            Port::new(
                o,
                if self.arch == "round" {
                    "round"
                } else {
                    self.arch
                },
                false,
                self.q.pick(3, 6, 10),
            )
        });
        let rim = window.map_or(0., |p| (1.1 * p.rim(&h)).min(0.4 * (l - 2. * p.half)));
        let around = window.map(|p| {
            (
                [p.mid - p.half - rim, p.mid + p.half + rim],
                [p.low - rim, p.top + rim],
            )
        });
        for u in &spans {
            out.trim += &f.rail(&h.frame, *u, &section);
        }
        // The dark body behind the plates also stops people.
        let body = [-0.01, d - 0.04];
        let door_top = door.map(|o| o.top());
        match (around, door_top) {
            (Some((u, v)), _) => {
                for (a, b) in [
                    ([0., u[0]], [foot, top]),
                    ([u[1], l], [foot, top]),
                    (u, [foot, v[0]]),
                    (u, [v[1], top]),
                ] {
                    out.solid += &f.strip(&h.frame, a, b, body);
                }
            }
            (None, Some(z)) => {
                for u in &spans {
                    out.solid += &f.strip(&h.frame, *u, [0., top], body);
                }
                let u = [spans[0][1], spans[1][0]];
                out.solid += &f.strip(&h.frame, u, [z + 0.05, top], body);
            }
            _ => out.solid += &f.strip(&h.frame, [0., l], [foot, top], body),
        }
        // Lines of light above the skirt and below the band.
        for z in [foot + 0.5 * line, band - 0.5 * line] {
            let u = if z < door_top.unwrap_or(0.) + 0.5 {
                spans.clone()
            } else {
                vec![[0., l]]
            };
            for u in u {
                let v = [z - 0.22 * line, z + 0.22 * line];
                out.trim += &f.inlay(&h.light, u, v, [0., d - 0.025]);
            }
        }
        let size = [
            (0.4 * l).clamp(0.7, 2.6),
            (0.3 * (rows[1] - rows[0])).clamp(0.6, 2.),
        ];
        let t = &mut out.trim;
        *t += &self.station_tiles(&field, ends, [band, top - 0.02], [2. * size[0], 1.], &h);
        if let (Some(p), Some((u, v))) = (window, around) {
            let line = p.line();
            let section = [
                [0., -0.02],
                [0., 1.3 * d],
                [0.25 * rim, 1.7 * d],
                [0.75 * rim, 1.7 * d],
                [rim, 1.3 * d],
                [rim, -0.02],
            ];
            *t += &f.mould(&h.frame, &line, &section, true);
            *t += &self.station_corners(&field, p, u, v, &h);
            for (a, b) in [
                ([ends[0], u[0]], rows),
                ([u[1], ends[1]], rows),
                (u, [rows[0], v[0]]),
                (u, [v[1], rows[1]]),
            ] {
                *t += &self.station_tiles(&field, a, b, size, &h);
            }
            // A visor above the glass.
            let z = p.top + rim;
            let visor = [
                [z - 0.4 * rim, 1.2 * d],
                [z - 0.6 * rim, 3. * d],
                [z - 0.35 * rim, 3. * d],
                [z + 0.3 * rim, 1.2 * d],
            ];
            *t += &f.rail(&h.panel, u, &visor);
        } else if let Some(o) = door {
            *t += &self.station_airlock(&f, o, &spans, ends, rows, [low, band], &h);
        } else {
            // Only a plain plate where the roof of a lower room ends.
            let from = s.crest + 0.1;
            let rows = if s.crest > 0. && from > rows[0] + 0.3 && from < rows[1] - 0.6 {
                *t += &f.strip(&h.panel, ends, [rows[0], from - h.joint], [0., d]);
                [from, rows[1]]
            } else {
                rows
            };
            *t += &self.station_blind(&field, ends, rows, size, s, &h);
        }
        // Ribs close every piece.
        for (u, side) in [([0., k.rib], 1.), ([l - k.rib, l], -1.)] {
            let skip =
                door.is_some_and(|o| u[0] < o.mid + o.half + 0.3 && u[1] > o.mid - o.half - 0.3);
            if !skip {
                *t += &self.station_rib(&f, u, side, [low, top], ground, &h, &k);
            }
        }
        out
    }
    /// Half a rib. Its front has a chamfer on the side of the plates.
    #[allow(clippy::too_many_arguments)]
    fn station_rib(
        &self,
        f: &Field,
        u: Flat,
        side: f64,
        v: Flat,
        ground: bool,
        h: &Hull,
        k: &Skin,
    ) -> String {
        let (a, b) = if side > 0. {
            (u[0], u[1])
        } else {
            (u[1], u[0])
        };
        let d = 1.6 * k.deep;
        let ring = |z: f64, d: f64| {
            let c = 0.35 * (b - a);
            [[a, -0.01], [b, -0.01], [b, d - c.abs()], [b - c, d], [a, d]]
                .map(|[u, d]| f.at([u, z], d.max(-0.005)))
                .to_vec()
        };
        let mut rings = vec![ring(v[0], if ground { 0.6 * d } else { d })];
        if ground {
            rings.push(ring(v[0] + 0.5, d));
        }
        rings.push(ring(v[1], d));
        loft(&h.shade, &rings)
    }
    /// A wall without windows: plates, and a service bay with pipes.
    fn station_blind(
        &mut self,
        f: &Field,
        u: Flat,
        v: Flat,
        size: Flat,
        s: &Span,
        h: &Hull,
    ) -> String {
        let (wide, tall) = (u[1] - u[0], v[1] - v[0]);
        let i = (s.at[0] / self.bay).round() as usize;
        let d = self.station_skin().deep;
        if !h.fine || wide < 1.4 || tall < 1.6 || i % 2 == 0 {
            return self.station_tiles(f, u, v, size, h);
        }
        let w = (0.34 * wide).min(1.1);
        let m = 0.5 * (u[0] + u[1]);
        let zone = [m - 0.5 * w, m + 0.5 * w];
        let mut t = self.station_tiles(f, [u[0], zone[0]], v, size, h);
        t += &self.station_tiles(f, [zone[1], u[1]], v, size, h);
        let r = 0.09 * w;
        for (mat, k, r) in [
            (&h.metal, -0.27, r),
            (&h.metal, -0.02, r),
            (&h.accent, 0.2, 0.55 * r),
            (&h.shade, 0.34, 0.55 * r),
        ] {
            let x = m + k * w;
            let line = [[x, v[0] - 0.02], [x, v[1] + 0.02]].map(|p| f.at(p, 0.6 * r - 0.03));
            t += &pipe(mat, &line, r, self.q.pick(6, 8, 14));
        }
        let n = (tall / 1.3).round().max(2.) as usize;
        for i in 0..n {
            let z = v[0] + tall * (i as f64 + 0.5) / n as f64;
            t += &f.plate(
                &h.frame,
                &tile(zone, [z - 0.07, z + 0.07], [0.03; 4]),
                [-0.05, 0.8 * d],
                h.bevel,
            );
        }
        t
    }
    /// The entrance: a deep collar of plates with light and marks.
    #[allow(clippy::too_many_arguments)]
    fn station_airlock(
        &mut self,
        f: &Field,
        o: Hole,
        spans: &[Flat],
        ends: Flat,
        rows: Flat,
        [low, band]: Flat,
        h: &Hull,
    ) -> String {
        let p = Port::new(o, shape(o), true, self.q.pick(3, 6, 10));
        let k = self.station_skin();
        let l = spans[1][1];
        let deep = (0.3 * o.half).clamp(0.4, 1.2);
        let rim = (0.34 * o.half)
            .clamp(0.22, 0.9)
            .min(0.75 * (band - p.top).max(0.2))
            .min((o.mid - o.half).min(l - o.mid - o.half).max(0.2));
        let line = Port { low, ..p }.line();
        let mut t = String::new();
        let body = [
            [0.02, -0.03],
            [0.02, deep - 0.08],
            [0.1_f64.min(0.3 * rim), deep],
            [0.45 * rim, deep],
            [rim, 0.45 * deep],
            [rim, -0.03],
        ];
        t += &f.mould(&h.frame, &line, &body, false);
        // Pale plates on the collar, a line of light in its throat.
        let shell = [
            [0.5 * rim, deep - 0.06],
            [0.52 * rim, deep + 0.02],
            [1.02 * rim, 0.45 * deep + 0.03],
            [1.02 * rim, 0.3 * deep],
        ];
        t += &f.mould(&h.panel, &line, &shell, false);
        let glow = bar([-0.005, 0.05], [0.5 * deep, 0.5 * deep + 0.06]);
        t += &f.mould(&h.light, &line, &glow, false);
        let mark = bar([0.16, 0.3 * rim.max(0.6)], [deep - 0.02, deep + 0.012]);
        if rim > 0.4 {
            t += &f.mould(&h.accent, &line, &mark, false);
        }
        // The step before the door.
        let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
        t += &f.strip(&h.frame, [a, b], [low.max(-0.35), -0.015], [-0.02, deep]);
        let f = f.raised(k.deep);
        let gap = [o.mid - o.half - 0.9 * rim, o.mid + o.half + 0.9 * rim];
        let size = [(0.4 * l).clamp(0.7, 2.), 0.3 * (rows[1] - rows[0])];
        for u in [[ends[0], gap[0]], [gap[1], ends[1]]] {
            t += &self.station_tiles(&f, u, rows, size, h);
        }
        t + &self.station_tiles(&f, gap, [p.top + 0.9 * rim, rows[1]], size, h)
    }

    /// A pylon with a line of light at each outer corner.
    pub(super) fn station_corner(&mut self, s: &Span) -> Drawn {
        let (mut h, k) = (self.station_hull(), self.station_skin());
        h.edges = true;
        let ground = s.low == 0.;
        let low = if ground { k.low } else { s.low };
        let out = 1.9 * k.deep;
        let covered = self.place.covered;
        let end = if covered {
            self.size[2] + 0.3
        } else if self.roof == "pitched" {
            self.top - 0.12
        } else {
            s.height
        };
        let ring = |a: f64, b: f64, z: f64| {
            let c = 0.22 * (b - a);
            tile([a, b], [a, b], [0.4 * c, 0., c, 0.])
                .into_iter()
                .map(|[x, y]| [x, y, z])
                .collect::<Vec<_>>()
        };
        let a = 0.06 - s.thick;
        let mut t = String::new();
        let mut rings = vec![ring(a, if ground { 0.5 * out } else { out }, low)];
        if ground {
            rings.push(ring(a, out, low + 0.6));
        }
        rings.push(ring(a, out, end));
        t += &loft(&h.frame, &rings);
        if !covered && matches!(self.roof, "flat" | "beams" | "vault") {
            // The head covers the seam between two slanted edges.
            let back = -k.lean - 0.06;
            let high = k.roof + 0.2;
            let z = end - 0.03;
            t += &loft(
                &h.frame,
                &[
                    ring(back, out, z),
                    ring(back, out, z + 0.4 * (high - z)),
                    ring(back, 0.1 * back, high),
                ],
            );
            let m = 0.5 * back;
            let r = 0.05;
            t += &cylinder(&h.metal, [m, m, high + 0.1], 0.6 * r, 0.24, 8, "");
            t += &format!(
                "  orb {} {} {} sides=8\n",
                h.accent,
                show([m, m, high + 0.24]),
                show([r; 3])
            );
        }
        let from = if ground { low + 0.66 } else { low + 0.1 };
        let (wide, tall) = (out - a, end - 0.08 - from);
        if tall < 0.4 {
            return Drawn {
                solid: String::new(),
                trim: t,
            };
        }
        let x = Field {
            o: [out, a, 0.],
            u: [0., 1., 0.],
            v: [0., 0., 1.],
        };
        let y = Field {
            o: [out, out, 0.],
            u: [-1., 0., 0.],
            v: [0., 0., 1.],
        };
        for (f, u) in [
            (x, [0.04 * wide, 0.72 * wide]),
            (y, [0.28 * wide, 0.96 * wide]),
        ] {
            let f = f.raised(0.03);
            t += &self.station_tiles(
                &f,
                u,
                [from, from + tall],
                [wide, (0.34 * tall).clamp(0.8, 2.6)],
                &h,
            );
        }
        // The chamfer glows.
        let c = 0.22 * wide;
        let r = std::f64::consts::FRAC_1_SQRT_2;
        let edge = Field {
            o: [out, out - c, 0.],
            u: [-r, r, 0.],
            v: [0., 0., 1.],
        };
        let c = c / r;
        for (mat, k, d) in [(&h.soft, 0.22, 0.012), (&h.light, 0.1, 0.02)] {
            let u = [(0.5 - k) * c, (0.5 + k) * c];
            t += &edge.strip(mat, u, [from, from + tall], [-0.01, d]);
        }
        Drawn {
            solid: String::new(),
            trim: t,
        }
    }

    /// The slanted edge between a wall and the roof, or the plates of a gable.
    pub(super) fn station_shoulder(&mut self, s: &Span) -> Drawn {
        self.station_vary(s);
        let (h, k) = (self.station_hull(), self.station_skin());
        let (l, d) = (s.length, k.deep);
        let mut t = String::new();
        let f = outer(l);
        match self.roof {
            "open" => {
                t += &f.strip(
                    &h.panel,
                    [0., l],
                    [s.height - 0.1, s.height + 0.06],
                    [-0.1, d + 0.04],
                )
            }
            "pitched" if s.end => {
                // Plates in steps below the slopes.
                let (top, rise) = (self.top, self.ceiling - self.top);
                let slope = rise / (0.5 * l);
                let cover = (0.01 * self.size[0]).clamp(0.08, 0.3);
                // It goes on to a higher room beside it, like the roof. U runs
                // against the wall.
                let [left, right] = self.leans_at(s.ends[1], top + rise + cover);
                let sides = if s.ends[1] {
                    [right, left]
                } else {
                    [left, right]
                };
                let ends = sides.map(|z| z.map_or(top, |z| z - cover));
                let edge = |x: f64| {
                    let end = ends[usize::from(x > 0.5 * l)];
                    end + (top + rise - end) * (1. - (x - 0.5 * l).abs() / (0.5 * l))
                };
                for (k, end) in ends.into_iter().enumerate() {
                    let x = k as f64 * l;
                    let mut line = vec![[x, top], [0.5 * l, top], [0.5 * l, top + rise]];
                    if end > top {
                        line.push([x, end]);
                    }
                    if k == 1 {
                        line.reverse();
                    }
                    t += &f.plate(&h.frame, &line, [-0.02, d - 0.04], 0.);
                }
                let n = (l / 2.2).round().clamp(2., 12.) as usize;
                for i in 0..n {
                    let [a, b] = [i, i + 1].map(|i| l * i as f64 / n as f64);
                    let high = edge(a).min(edge(b)) - 0.05;
                    t += &self.station_tiles(&f.raised(d), [a, b], [top, high], [3., 1.4], &h);
                }
                for side in [-1., 1.] {
                    let p = |x: f64, z: f64| f.at([0.5 * l + side * x, z], 0.5 * d);
                    let k = usize::from(side > 0.);
                    let a = if sides[k].is_some() {
                        p(0.5 * l, ends[k] + 0.4 * cover)
                    } else {
                        let e = 0.02 * l;
                        p(0.5 * l + e, top - slope * e + 0.4 * cover)
                    };
                    let b = p(0., top + rise + 0.4 * cover);
                    t += &beam(&h.shade, a, b, 1.6 * d, 1.5 * cover);
                }
            }
            "pitched" => {}
            _ => {
                let low = s.height - 0.02;
                let high = k.roof + 0.1;
                let body = [
                    [low, -0.02],
                    [low, d],
                    [high, -k.lean],
                    [high - 0.14, -k.lean],
                ];
                t += &f.rail(&h.frame, [0., l], &body);
                let v = [0., -k.lean - d, high - low];
                let long = (v[1] * v[1] + v[2] * v[2]).sqrt();
                let slope = Field {
                    o: [l, d, low],
                    u: [-1., 0., 0.],
                    v: v.map(|x| x / long),
                };
                let up = slope.raised(0.04);
                // An end wall repeats the ribs of its bays.
                let n = if s.end {
                    (l / self.bay).round().max(1.) as usize
                } else {
                    1
                };
                for i in 0..n {
                    let [a, b] = [i, i + 1].map(|i| l * i as f64 / n as f64);
                    let u = [a + k.rib, b - k.rib];
                    t += &self.station_tiles(
                        &up,
                        u,
                        [0.06 * long, 0.78 * long],
                        [0.5 * (b - a), long],
                        &h,
                    );
                    t += &up.strip(&h.light, u, [0.84 * long, 0.9 * long], [-0.05, -0.02]);
                    for u in [[a, a + k.rib], [b - k.rib, b]] {
                        t += &slope.strip(&h.shade, u, [-0.02, long], [-0.02, 0.6 * d]);
                    }
                }
            }
        }
        Drawn {
            solid: String::new(),
            trim: t,
        }
    }

    /// Plates and equipment on the roof of one bay.
    pub(super) fn station_roof(&mut self, s: &Span) -> Drawn {
        self.station_vary(s);
        let (h, k) = (self.station_hull(), self.station_skin());
        let l = s.length;
        let out = self.half[0] + self.thick;
        let mut t = String::new();
        let (first, last) = (s.at[0] < 1e-3, s.at[0] + l > s.at[1] - 1e-3);
        match self.roof {
            "open" => {}
            "vault" => {
                let n = self.station_steps();
                let ([half, _], top, rise) = (self.half, self.top, self.rise);
                let e = self.thick.min(0.6);
                let at = |i: usize| {
                    let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
                    [-(half + e) * b, top + (rise + e) * a]
                };
                for i in 0..n {
                    let ([a, c], [b, d]) = (at(i), at(i + 1));
                    let w = distance([a, c], [b, d]);
                    let f = Field {
                        o: [a, l, c],
                        u: [0., -1., 0.],
                        v: [(b - a) / w, 0., (d - c) / w],
                    };
                    for u in [[0., k.rib], [l - k.rib, l]] {
                        t += &f.strip(&h.shade, u, [0., w], [-0.02, 0.24]);
                    }
                    let step = i.min(n - 1 - i);
                    let u = [k.rib, l - k.rib];
                    if step == n / 4 {
                        t += &f.strip(&h.light, u, [0.4 * w, 0.6 * w], [-0.01, 0.03]);
                        continue;
                    }
                    t += &self.station_tiles(&f.raised(0.08), u, [0., w], [0.5 * l, w], &h);
                }
                let under: Vec<_> = (n / 2..=n).map(at).map(|[x, z]| [x.max(0.), z]).collect();
                for o in self.leans(s, top + rise + e + 0.26) {
                    t += &self.lean_body([&h.panel, &h.frame], &o, &under);
                    t += &self.station_lean(&o, &h, &k);
                }
            }
            "pitched" => {
                let rise = self.ceiling - self.top;
                let cover = (0.01 * self.size[0]).clamp(0.08, 0.3);
                let eave = (0.03 * self.size[0] + 0.15).min(self.overhang);
                let long = (out * out + rise * rise).sqrt();
                let ridge = self.ceiling + cover;
                let leans = self.leans(s, ridge);
                for o in &leans {
                    let under = [[0., ridge], [out, self.top + cover]];
                    t += &self.lean_body([&h.panel, &h.frame], o, &under);
                    t += &self.station_lean(o, &h, &k);
                }
                let [y0, y1] = self.over_ends(s);
                let free = |side: f64| !leans.iter().any(|o| o.covers(side, [0., l]));
                for side in [-1., 1.].into_iter().filter(|side| free(*side)) {
                    // The last strip of the roof lies on the wall below a higher room.
                    for y in [[y0, 0.], [l, y1]].into_iter().filter(|y| y[1] > y[0]) {
                        let p = |x: f64, z: f64| {
                            [side * x, self.top + rise * (1. - x / out) + cover + z]
                        };
                        let e = out + eave;
                        let line = [p(e, -cover), p(0., -cover), p(0., 0.08), p(e, 0.08)];
                        t += &plate(&h.shade, &line, y);
                    }
                    let v = [-side * out / long, 0., rise / long];
                    let f = Field {
                        o: [side * out, if side > 0. { 0. } else { l }, self.top + cover],
                        u: [0., side, 0.],
                        v,
                    };
                    let f = f.raised(0.05);
                    let w = [-eave, long - 0.1];
                    let u = [k.rib, l - k.rib];
                    t += &self.station_tiles(&f, u, w, [0.5 * l, 0.24 * long], &h);
                    for u in [[0., k.rib], [l - k.rib, l]] {
                        t += &f.strip(&h.shade, u, w, [-0.08, 0.08]);
                    }
                }
                let z = self.ceiling + cover;
                t += &block(&h.frame, [-0.22, y0, z - 0.12], [0.22, y1, z + 0.12]);
                t += &block(&h.light, [-0.05, y0, z + 0.1], [0.05, y1, z + 0.135]);
            }
            _ => {
                let f = Field {
                    o: [0., 0., k.roof],
                    ..UP
                };
                let half = out - k.lean - 0.02;
                let u = [k.rib, l - k.rib];
                for y in [[0., k.rib], [l - k.rib, l]] {
                    t += &f.strip(&h.shade, [-half, half], y, [-0.02, 0.16]);
                }
                let spine = (0.16 * half).clamp(0.2, 1.1);
                let wide = half - spine;
                for side in [-1., 1.] {
                    let x = if side > 0. {
                        [spine, half]
                    } else {
                        [-half, -spine]
                    };
                    t += &self.station_tiles(
                        &f.raised(0.05),
                        x,
                        u,
                        [(0.5 * wide).max(0.8), 0.5 * l],
                        &h,
                    );
                }
                let hump = [
                    [-spine, -0.02],
                    [-spine, 0.1],
                    [-0.7 * spine, 0.26],
                    [0.7 * spine, 0.26],
                    [spine, 0.1],
                    [spine, -0.02],
                ];
                let ring = |y: f64| hump.map(|[x, z]| [x, y, k.roof + z]).to_vec();
                t += &loft(&h.panel, &[ring(0.), ring(l)]);
                if h.fine {
                    let slots = [u[0] + 0.12 * l, u[1] - 0.12 * l];
                    t += &self.station_slots(
                        &f.raised(0.26),
                        [-0.5 * spine, 0.5 * spine],
                        slots,
                        &h,
                    );
                    if !self.place.passage && half > 2. {
                        let i = (s.at[0] / l).round() as usize;
                        t += &self.station_gear(
                            &f,
                            half,
                            [spine, l],
                            [i, usize::from(first), usize::from(last)],
                            &h,
                        );
                    }
                }
            }
        }
        Drawn {
            solid: String::new(),
            trim: t,
        }
    }
    /// Plates on a roof up to a higher wall, with a dark strip along it.
    fn station_lean(&mut self, o: &Lean, h: &Hull, k: &Skin) -> String {
        let out = self.half[0] + self.thick;
        let [y0, y1] = o.y;
        let (l, up) = (y1 - y0, o.z[1] - o.z[0]);
        let long = (out * out + up * up).sqrt();
        let f = Field {
            o: [o.side * out, if o.side > 0. { y0 } else { y1 }, o.z[1]],
            u: [0., o.side, 0.],
            v: [-o.side * out / long, 0., -up / long],
        };
        let u = [k.rib, l - k.rib];
        let w = [0.3, long - 0.25];
        let mut t = self.station_tiles(&f.raised(0.05), u, w, [0.5 * l, 0.24 * long], h);
        for u in [[0., k.rib], [l - k.rib, l]] {
            t += &f.strip(&h.shade, u, [0., w[1]], [-0.08, 0.08]);
        }
        t + &f.strip(&h.shade, u, [0.02, 0.28], [-0.05, 0.14])
    }
    /// A mast, a dish, coolers and vents take turns.
    fn station_gear(
        &mut self,
        f: &Field,
        half: f64,
        [spine, l]: Flat,
        [i, first, last]: [usize; 3],
        h: &Hull,
    ) -> String {
        let z = f.o[2] + 0.06;
        let mid = 0.5 * l;
        let x = 0.5 * (spine + half) + 0.05 * half;
        let r = (0.3 * (half - spine)).min(0.36 * l).min(1.6);
        let sides = self.q.pick(8, 12, 20);
        let mut t = String::new();
        if last == 1 {
            // A dish that looks up into the sky.
            let c = [-x, mid, z];
            t += &cylinder(&h.frame, [c[0], c[1], z + 0.15], 0.55 * r, 0.3, 8, "");
            t += &cylinder(
                &h.metal,
                [c[0], c[1], z + 0.3 + 0.3 * r],
                0.12 * r,
                0.7 * r,
                8,
                "",
            );
            let bowl = [
                [0.1, 0.],
                [0.5, 0.1],
                [0.85, 0.3],
                [1.1, 0.58],
                [1.06, 0.6],
                [0.8, 0.36],
                [0.45, 0.17],
                [0.05, 0.08],
            ];
            let turn = format!(
                " rot=-52,0,24 at={}\n",
                show([c[0], c[1], z + 0.3 + 0.55 * r])
            );
            let mut dish = lathe(
                &h.panel,
                [0.; 3],
                &bowl.map(|p| p.map(|v| v * r)),
                2 * sides,
            );
            dish += &cylinder(&h.metal, [0., 0., 0.45 * r], 0.03 * r, 0.8 * r, 6, "");
            dish += &cylinder(&h.accent, [0., 0., 0.85 * r], 0.1 * r, 0.12 * r, 8, "");
            t += &dish
                .lines()
                .map(|l| format!("{l}{turn}"))
                .collect::<String>();
            // The mast with its cross arms.
            let high = (0.7 * self.size[2]).clamp(2.2, 7.);
            let p = [x, mid];
            t += &cylinder(&h.frame, [p[0], p[1], z + 0.12], 0.3, 0.24, 8, "");
            t += &cylinder(
                &h.shade,
                [p[0], p[1], z + 0.35 * high],
                0.075,
                0.7 * high,
                8,
                "",
            );
            t += &cylinder(
                &h.metal,
                [p[0], p[1], z + 0.8 * high],
                0.035,
                0.4 * high,
                6,
                "",
            );
            for (k, w) in [(0.5, 0.75), (0.62, 0.55), (0.74, 0.35)] {
                let z = z + k * high;
                t += &block(
                    &h.metal,
                    [p[0] - w, p[1] - 0.025, z],
                    [p[0] + w, p[1] + 0.025, z + 0.05],
                );
                t += &block(
                    &h.accent,
                    [p[0] + w, p[1] - 0.05, z - 0.1],
                    [p[0] + w + 0.06, p[1] + 0.05, z + 0.16],
                );
            }
            t += &format!(
                "  orb {} {} 0.07,0.07,0.07 sides=8\n",
                h.light,
                show([p[0], p[1], z + high])
            );
            return t;
        }
        if i % 2 == 0 || first == 1 {
            // Coolers: blades in a frame.
            for side in [-1., 1.] {
                let u = [side * x - 0.9 * r, side * x + 0.9 * r];
                let v = [mid - 0.8 * r, mid + 0.8 * r];
                let line = tile(u, v, [0.2 * r; 4]);
                t += &f.plate(&h.shade, &line, [0., 0.42], 4. * h.bevel);
                t += &self.station_slots(
                    &f.raised(0.42),
                    [u[0] + 0.15 * r, u[1] - 0.15 * r],
                    [v[0] + 0.12 * r, v[1] - 0.12 * r],
                    h,
                );
            }
        } else {
            // Round vents and a tank.
            for y in [mid - 0.42 * r, mid + 0.62 * r] {
                let hat = [
                    [0.3, 0.],
                    [0.3, 0.3],
                    [0.44, 0.34],
                    [0.44, 0.46],
                    [0.2, 0.58],
                    [0.02, 0.58],
                    [0.02, 0.],
                ];
                t += &lathe(
                    &h.metal,
                    [x, y, z],
                    &hat.map(|[a, b]| [a * r, b * r]),
                    sides,
                );
            }
            let a = 0.34 * r;
            let tank = |y: f64, k: f64| {
                format!("{},{}", show([-x, mid + y * r, z + 0.1 + a]), neat(k * a))
            };
            t += &format!(
                "  tube {} {} {} {} {} steps=1 sides={sides}\n",
                h.panel,
                tank(-0.95, 0.6),
                tank(-0.8, 1.),
                tank(0.8, 1.),
                tank(0.95, 0.6)
            );
            for y in [-0.5, 0.5] {
                t += &block(
                    &h.frame,
                    [-x - 1.1 * a, mid + y * r - 0.06, z - 0.02],
                    [-x + 1.1 * a, mid + y * r + 0.06, z + 0.16 + a],
                );
            }
        }
        t
    }

    /// The keel below one bay. It draws in at both ends of a module.
    pub(super) fn station_keel(&mut self, s: &Span) -> Drawn {
        self.station_vary(s);
        let (h, k) = (self.station_hull(), self.station_skin());
        let l = s.length;
        let (out, t0) = (self.half[0] + self.thick, self.thick);
        let passage = self.place.passage;
        let deep = (0.09 * self.size[0]).clamp(0.35, 1.5);
        let side = (1.1 * deep).min(0.5 * out);
        let z = k.low + 0.02;
        let ring = |y: f64, d: f64| {
            let x = out - side * d / deep;
            vec![[-out, y, z], [out, y, z], [x, y, z - d], [-x, y, z - d]]
        };
        let (first, last) = (s.at[0] < 1e-3, s.at[0] + l > s.at[1] - 1e-3);
        let run = (0.8 * l).min(1.4 * deep);
        let ends = if passage { 0. } else { t0 };
        let mut rings = vec![];
        let [mut a, mut b] = [0., l];
        if first {
            rings.push(ring(-ends, 0.02));
            a = run - ends;
        }
        rings.push(ring(a, deep));
        if last {
            b = l - run + ends;
            if b > a + 0.05 {
                rings.push(ring(b, deep));
            } else {
                b = a;
            }
            rings.push(ring(l + ends, 0.02));
        } else {
            rings.push(ring(b, deep));
        }
        let mut t = loft(&h.frame, &rings);
        if b - a < 0.6 {
            return Drawn {
                solid: String::new(),
                trim: t,
            };
        }
        // Plates below and on both slopes, seen from underneath.
        let u = [a + k.rib, b - k.rib];
        let half = out - side;
        let under = Field {
            o: [0., 0., z - deep - 0.05],
            ..DOWN
        };
        let v = [-u[1], -u[0]];
        let spine = 0.24 * half;
        for x in [[-half, -spine], [spine, half]] {
            t += &self.station_tiles(&under, x, v, [(0.8 * half).max(0.8), 0.5 * l], &h);
        }
        let long = (side * side + deep * deep).sqrt();
        for k in [-1., 1.] {
            let f = Field {
                o: [k * half, if k > 0. { 0. } else { l }, z - deep],
                u: [0., k, 0.],
                v: [k * side / long, 0., deep / long],
            };
            let u = if k > 0. { u } else { [l - u[1], l - u[0]] };
            t += &self.station_tiles(
                &f.raised(0.05),
                u,
                [0.05 * long, 0.86 * long],
                [0.5 * l, long],
                &h,
            );
        }
        // Conduits and a line of light along the middle.
        let y = [a, b];
        let r = 0.2 * spine;
        for (mat, x) in [(&h.metal, -0.62), (&h.metal, 0.62)] {
            let p = y.map(|y| [x * spine, y, z - deep - 0.7 * r]);
            t += &pipe(mat, &p, r, self.q.pick(6, 8, 14));
        }
        t += &under.strip(&h.light, [-0.12 * spine, 0.12 * spine], v, [0., 0.07]);
        for y in [[a, a + k.rib], [b - k.rib, b]] {
            t += &under.strip(&h.shade, [-half, half], [-y[1], -y[0]], [0., 0.16]);
        }
        Drawn {
            solid: String::new(),
            trim: t,
        }
    }
}
