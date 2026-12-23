//! The desert house from outside: thick plaster on a painted foot, arched
//! windows in tiled frames, wooden bays, a parapet with stepped merlons, a
//! tall portal and a dome over the largest room.
use super::super::covers::slide;
use super::super::openings::{Around, Drawn, Edge, Span as Piece, outwards};
use super::*;

pub(super) const MATERIALS: &str = "mat ThDesertPlaster e2c39b detail=plaster age=.45 smooth=40";

/// Heights that all sides of one storey share.
struct Form {
    /// Surface of the flat roof, or the floor of the next storey.
    roof: f64,
    /// Upper edge of the solid parapet and height of a merlon.
    crest: f64,
    merlon: f64,
    /// Painted band below the roof: lower edge and height.
    band: [f64; 2],
    foot: f64,
    /// How far the bands stand out.
    out: f64,
}
/// Whether a room beside an edge hides everything there.
fn hidden(top: f64, height: f64) -> bool {
    top > height - 0.3
}

impl Kit<'_> {
    fn desert_form(&self, p: &Around, end: bool) -> Form {
        let [width, _, height] = self.size;
        let shell = self.thick.min(0.6);
        let roof = match self.roof {
            _ if self.place.covered => height + 0.6,
            "open" => height,
            "flat" => self.top + (0.02 * width).clamp(0.2, 1.),
            "vault" if end => height + shell,
            "vault" | "pitched" => self.top,
            _ => self.top + 0.25,
        };
        let merlon = (0.055 * roof).clamp(0.34, 0.8);
        let rail = !p.over && self.roof != "pitched" && (self.roof != "open" || self.place.covered);
        let crest = roof + if rail { 0.45 } else { 0. };
        let h = (0.05 * roof).clamp(0.2, 0.6);
        Form {
            roof,
            crest,
            merlon: if rail { merlon } else { 0. },
            band: [roof - 1.5 * h, h],
            foot: (0.13 * roof).clamp(0.45, 1.3),
            out: (0.012 * width).clamp(0.05, 0.14),
        }
    }

    /// Stepped teeth on a parapet, from `y[0]` to `y[1]`.
    fn desert_teeth(&self, x: [f64; 2], y: [f64; 2], z: f64, tall: f64) -> String {
        let [plaster, trim] = ["Plaster", "Trim"].map(|r| self.mat(r));
        let l = x[1] - x[0];
        let mut s = block(
            &trim,
            [x[0], y[0] - 0.05, z - 0.02],
            [x[1], y[1] + 0.06, z + 0.08],
        );
        let n = (l / (1.55 * tall)).round().max(1.);
        let w = l / n;
        let steps: &[[f64; 2]] = if self.q == Quality::Blockout {
            &[[0.14, 1.]]
        } else {
            &[[0.1, 0.38], [0.2, 0.7], [0.32, 1.]]
        };
        for i in 0..n as usize {
            let at = |k: f64| x[0] + (i as f64 + k) * w;
            let mut from = 0.;
            for (j, [k, h]) in steps.iter().enumerate() {
                // Upper steps are a little thinner, no two faces share a plane.
                let d = 0.004 * j as f64;
                s += &block(
                    &plaster,
                    [at(*k), y[0] + d, z + 0.075 + from * tall],
                    [at(1. - k), y[1] - d, z + 0.08 + h * tall],
                );
                from = *h;
            }
        }
        s
    }
    /// Tiles between two red lines, with the ends of the roof beams below.
    fn desert_band(&self, x: [f64; 2], f: &Form, beams: bool) -> String {
        let [trim, clay, tile, blue, wood] =
            ["Trim", "Clay", "Tile", "Blue", "Wood"].map(|r| self.mat(r));
        let ([z, h], l) = (f.band, x[1] - x[0]);
        let o = f.out;
        let mut s = block(&tile, [x[0], -0.05, z], [x[1], 0.7 * o, z + h]);
        for (mat, a, b, out) in [
            (&clay, z - 0.18 * h, z + 0.02, o),
            (&clay, z + h - 0.02, z + 1.16 * h, o),
            (&trim, z + 1.15 * h, z + 1.5 * h, 1.7 * o),
        ] {
            s += &block(mat, [x[0], -0.05, a], [x[1], out, b]);
        }
        if self.q == Quality::Blockout {
            return s;
        }
        let n = (l / (1.05 * h)).round().max(1.);
        let row = |motif, first: f64, r: f64, out: f64| Row {
            motif,
            first: x[0] + first * l / n,
            step: l / n,
            at: z + 0.5 * h,
            r: [r * l / n, r * h],
            u: x,
            v: [z, z + h],
            d: [-0.02, 0.7 * o + out],
        };
        let face = |u: f64, v: f64, d: f64| [u, d, v];
        s += &row(STAR, 0.5, 0.43, 0.012).draw(&trim, &face);
        s += &row(DIAMOND, 0.5, 0.2, 0.02).draw(&clay, &face);
        s += &row(DIAMOND, 0., 0.2, 0.012).draw(&blue, &face);
        if beams {
            let r = (0.17 * h).clamp(0.05, 0.1);
            let n = (l / 0.85).round().clamp(1., 60.);
            let long = 0.34 + 2. * o;
            for i in 0..n as usize {
                let at = [
                    x[0] + (i as f64 + 0.5) * l / n,
                    0.5 * long - 0.05,
                    z - 0.18 * h - 2.2 * r,
                ];
                s += &cylinder(&wood, at, r, long, self.q.pick(5, 7, 12), " angle=90,0,0");
            }
        }
        s
    }
    /// The painted foot of a wall, slightly thicker at the ground.
    fn desert_foot(&self, x: [f64; 2], f: &Form, p: &Around) -> String {
        let [plaster, trim, clay] = ["Plaster", "Trim", "Clay"].map(|r| self.mat(r));
        let slope = |mat: &str, z: [f64; 2], y: [f64; 2]| {
            let ring = |x: f64| {
                vec![
                    [x, -0.05, z[0]],
                    [x, y[0], z[0]],
                    [x, y[1], z[1]],
                    [x, -0.05, z[1]],
                ]
            };
            loft(mat, &[ring(x[0]), ring(x[1])])
        };
        let ground = self.place.z.abs() < 0.1;
        let mut s = String::new();
        let mut low = 0.;
        if ground {
            low = -0.3;
            if p.lift > 0.15 {
                low = 0.02;
                let deep = 0.14 + 0.09 * p.lift;
                s += &slope(&plaster, [-p.lift - 0.4, 0.03], [deep + 0.06, 0.15]);
                s += &block(&trim, [x[0], -0.05, 0.0], [x[1], 0.19, 0.09]);
            }
        }
        let k = 0.09;
        s += &slope(&clay, [low, f.foot], [k + 0.03, k - 0.02]);
        s += &block(
            &trim,
            [x[0], -0.05, f.foot - 0.01],
            [x[1], k + 0.01, f.foot + 0.07],
        );
        s
    }
    /// Lobes of two colours around an arch, in a flat frame with tiles above.
    fn desert_surround(&self, o: Hole, limit: f64) -> String {
        let [trim, clay, tile] = ["Trim", "Clay", "Tile"].map(|r| self.mat(r));
        let rim = (0.26 * o.half).clamp(0.08, 0.4);
        let mut s = String::new();
        if self.q == Quality::Blockout {
            return outwards(&self.frame(&trim, o, -0.005, rim, [-0.07, 0.03]), 0.);
        }
        let n = self.q.pick(5, 7, 9);
        let deep = (0.12 * o.half).min(0.1);
        let drop = if o.sill > 0.3 { 0.26 } else { 0. };
        s += &outwards(
            &self.desert_lobes(&[&trim, &clay], o, n, [deep, rim, drop], [-0.07, 0.05]),
            0.,
        );
        let (a, z) = (o.half + 1.3 * rim, o.top() + 1.3 * rim);
        let k = 0.3 * rim;
        let low = if o.sill > 0.3 { o.sill - 0.1 } else { 0. };
        if z + 1.2 * rim > limit {
            return s;
        }
        for side in [-1., 1.] {
            let x = [a, a + k].map(|v| o.mid + side * v);
            s += &block(
                &trim,
                [x[0].min(x[1]), -0.03, low],
                [x[0].max(x[1]), 0.06, z],
            );
        }
        let high = z + 0.9 * rim;
        s += &block(
            &trim,
            [o.mid - a - k, -0.03, z - 0.01],
            [o.mid + a + k, 0.062, high],
        );
        s += &block(
            &tile,
            [o.mid - a, -0.03, z + 0.22 * rim],
            [o.mid + a, 0.075, z + 0.68 * rim],
        );
        // Glazed corners above the arch.
        let r = 0.36 * rim;
        for side in [-1., 1.] {
            let at = [o.mid + side * (a - 1.7 * r), z - 1.7 * r];
            s += &outwards(&self.desert_star(at, r, 0., [-1e6, 1e6]), 0.);
        }
        if low > 0. {
            s += &block(
                &trim,
                [o.mid - a - 2. * k, -0.03, low - 0.1],
                [o.mid + a + 2. * k, 0.13, low + 0.01],
            );
        }
        s
    }
    /// A window that is closed: a pierced screen before dark tiles.
    fn desert_false(&self, o: Hole, limit: f64) -> String {
        let n = self.q.pick(6, 10, 14);
        let mut s = outwards(
            &plate(&self.mat("Blue"), &o.path(n, 0.004), [-0.015, 0.03]),
            0.,
        );
        if self.q != Quality::Blockout {
            let cell = o.half.max((o.top() - o.sill) / 8.);
            let cell = 2. * o.half / (2. * o.half / cell).round().max(1.);
            s += &screen(
                &self.mat("Trim"),
                &|u, v, d| [u, 0.05 + d, v],
                &o.path(n, 0.),
                [o.mid, o.spring],
                [cell; 2],
                0.13 * cell,
                [-0.05, 0.],
            );
        }
        s + &self.desert_surround(o, limit)
    }
    /// A closed wooden bay on brackets, with pierced sides and a small roof.
    fn desert_oriel(&self, mid: f64, [low, high]: [f64; 2], wide: f64) -> String {
        let [wood, trim] = ["Wood", "Trim"].map(|r| self.mat(r));
        let (a, deep) = (0.5 * wide, (0.36 * wide).clamp(0.45, 0.8));
        let h = high - low;
        let [sill, head] = [low + 0.3 * h, high - 0.12 * h];
        let p = 0.045;
        let mut s = String::new();
        // Brackets, floor, closed lower part, head and roof.
        for i in 0..3 {
            let x = mid + (i as f64 - 1.) * (a - 0.12);
            let line = [
                [-0.03, low - 0.62 * deep],
                [0.09, low - 0.62 * deep],
                [0.95 * deep, low - 0.06],
                [0.95 * deep, low + 0.01],
                [-0.03, low + 0.01],
            ];
            let ring = |x: f64| line.map(|[y, z]| [x, y, z]).to_vec();
            s += &loft(&wood, &[ring(x - 0.06), ring(x + 0.06)]);
        }
        s += &block(
            &wood,
            [mid - a - 0.05, -0.03, low],
            [mid + a + 0.05, deep + 0.05, low + 0.09],
        );
        s += &block(
            &wood,
            [mid - a + 0.02, -0.03, low + 0.08],
            [mid + a - 0.02, deep - 0.02, sill],
        );
        s += &block(
            &trim,
            [mid - a - 0.02, -0.03, sill - 0.01],
            [mid + a + 0.02, deep + 0.03, sill + 0.05],
        );
        s += &block(&wood, [mid - a, -0.03, head], [mid + a, deep, high]);
        s += &block(
            &wood,
            [mid - a + 0.05, -0.03, sill],
            [mid + a - 0.05, deep - 0.09, head + 0.01],
        );
        let e = 0.16;
        let up = 0.34 * deep;
        let ring = |x: [f64; 2], y: f64, z: f64| {
            vec![
                [x[0], -0.03, z],
                [x[0], y, z],
                [x[1], y, z],
                [x[1], -0.03, z],
            ]
        };
        s += &loft(
            &self.mat("Clay"),
            &[
                ring([mid - a - e, mid + a + e], deep + e, high - 0.01),
                ring([mid - a - e, mid + a + e], deep + e, high + 0.07),
                ring([mid - 0.5 * a, mid + 0.5 * a], 0.3 * deep, high + 0.07 + up),
            ],
        );
        if self.q == Quality::Blockout {
            return s;
        }
        // Panels on the closed part, posts and screens above it.
        let n = (wide / 0.6).round().max(2.) as usize;
        let step = (wide - 2. * p) / n as f64;
        for i in 0..=n {
            let x = mid - a + p + i as f64 * step;
            s += &block(
                &wood,
                [x - p, deep - 0.1, low + 0.08],
                [x + p, deep + 0.012, head + 0.01],
            );
        }
        for x in [mid - a + 0.01, mid + a - 0.09] {
            s += &block(&wood, [x, -0.03, low + 0.08], [x + 0.08, 0.06, head + 0.01]);
        }
        for i in 0..n {
            let x = mid - a + p + (i as f64 + 0.5) * step;
            let [b, c] = [0.5 * step - 2. * p, 0.5 * (sill - low - 0.09) - 0.06];
            if b > 0.05 && c > 0.05 {
                let z = 0.5 * (low + 0.09 + sill);
                s += &block(
                    &trim,
                    [x - b, deep - 0.05, z - c],
                    [x + b, deep - 0.006, z + c],
                );
                s += &block(
                    &wood,
                    [x - b + 0.03, deep - 0.05, z - c + 0.03],
                    [x + b - 0.03, deep + 0.002, z + c - 0.03],
                );
            }
        }
        let rows = ((head - sill) / (0.5 * step)).round().max(1.);
        let tall = (head - sill) / rows;
        let net = |l: [f64; 2], n: f64, face: Face| {
            let line = [[l[0], sill], [l[1], sill], [l[1], head], [l[0], head]];
            let cell = [(l[1] - l[0]) / n, tall];
            let mid = [l[0] + 0.5 * cell[0], sill + 0.5 * tall];
            screen(
                &wood,
                face,
                &line,
                mid,
                cell,
                0.12 * tall.min(cell[0]),
                [-0.035, 0.],
            )
        };
        s += &net([mid - a + p, mid + a - p], 2. * n as f64, &|u, v, d| {
            [u, deep - 0.03 + d, v]
        });
        for side in [-1., 1.] {
            let face = |u: f64, v: f64, d: f64| [mid + side * (a - 0.02 + d), u, v];
            s += &net([0., deep - 0.05], 2., &face);
        }
        s
    }

    pub(super) fn desert_facade(&mut self, s: &Piece) -> Drawn {
        let p = s.around;
        if self.place.z < -0.1 || hidden(s.low, self.size[2]) {
            return Drawn::default();
        }
        let f = self.desert_form(&p, s.end);
        let plaster = self.mat("Plaster");
        let (l, t) = (s.length, s.thick);
        // The corner takes the first metre of an end wall.
        let end = |e: Edge| match (e, s.end) {
            (Edge::Corner, true) => -t,
            (Edge::Blunt, false) => t,
            _ => 0.,
        };
        let x = [-end(p.ends[0]), l + end(p.ends[1])];
        if x[1] - x[0] < 0.02 {
            return Drawn::default();
        }
        let opening = s.hole.filter(|_| s.low == 0.);
        let door = opening.filter(|_| s.door);
        let window = opening.filter(|_| !s.door);
        let mut solid = String::new();
        let mut body = String::new();
        // Fresh plaster over the bare wall, open where the window is.
        let skin = 0.03;
        let low = s.low.max(0.);
        let long = x[1] - x[0];
        if s.low > 0. {
            body += &block(&plaster, [x[0], -0.05, low], [x[1], skin, f.roof]);
        } else {
            let hole = opening.map(|h| Hole {
                mid: h.mid - x[0],
                ..h
            });
            let text = self.wall(&plaster, long, f.roof, [0., skin + 0.03], hole, 0.);
            body += &slide(&outwards(&text, skin), x[0]);
        }
        // The parapet stands on the wall, also above a high beam.
        if f.crest > s.height + 0.02 {
            let deep = if p.over || f.merlon == 0. { t } else { 0.35 };
            let side = |e: Edge| if s.end || e == Edge::Inside { 0. } else { t };
            let a = [-side(p.ends[0]), l + side(p.ends[1])];
            body += &block(
                &plaster,
                [a[0], -t, s.height - 0.02],
                [a[1], -0.012, f.roof - 0.012],
            );
            if f.merlon > 0. {
                body += &block(
                    &plaster,
                    [x[0], -deep, f.roof - 0.02],
                    [x[1], skin, f.crest],
                );
            }
        }
        if f.merlon > 0. {
            body += &self.desert_teeth(x, [-0.32, skin - 0.01], f.crest, f.merlon);
        }
        body += &self.desert_band(x, &f, !p.over);
        if s.low == 0. {
            let feet = door.map_or(vec![x], |h| {
                let a = h.half + 0.3;
                vec![[x[0], h.mid - a], [h.mid + a, x[1]]]
            });
            for x in feet.into_iter().filter(|x| x[1] - x[0] > 0.02) {
                body += &self.desert_foot(x, &f, &p);
            }
        }
        // Flat strips between the bays.
        let limit = f.band[0] - 0.3 * f.band[1];
        let strip = (0.05 * self.bay).clamp(0.1, 0.35);
        let from = low.max(f.foot + 0.06);
        for (i, side) in [(0, 1.), (1, -1.)] {
            let a = i as f64 * l;
            let free = opening.is_none_or(|h| (a - h.mid).abs() - h.half > 2.2 * strip);
            if p.ends[i] == Edge::Inside && free && limit - from > 1. {
                let b = a + side * strip;
                body += &block(&plaster, [a.min(b), -0.02, from], [a.max(b), 0.085, limit]);
            }
        }
        let upper = self.place.z > 0.1;
        let wide = (0.62 * l).clamp(1.2, 2.6);
        let fits = l > wide + 0.7 && s.low == 0. && limit > 2.6;
        // A bay in the middle of an end wall, and at every other side window.
        let turn = if s.end {
            p.bay[0] == p.bay[1] / 2
        } else {
            p.bay[0] % 2 == 1
        };
        if door.is_none() && fits && turn && (upper || limit > 5.6) {
            let low = if upper { 0.75 } else { (0.5 * limit).max(3.1) };
            let high = (low + 2.1).min(limit - 0.55);
            let mid = window.map_or(0.5 * l, |h| h.mid);
            let wide = window.map_or(wide, |h| wide.max(2. * h.half + 0.5).min(l - 0.5));
            let covers = window.is_none_or(|h| h.sill > low - 0.1 && h.top() < high);
            if high - low > 1.3 && covers {
                body += &self.desert_oriel(mid, [low, high], wide);
                return Drawn { solid, trim: body };
            }
        }
        if let Some(h) = window {
            body += &self.desert_surround(h, limit);
        } else if door.is_none() && s.low == 0. && l > 1.7 {
            // The blind window takes the place of a real one.
            let half = (0.17 * l).min(0.55);
            let top = (0.74 * limit).min(limit - 1.6 * half);
            let sill = (top - 4.4 * half).max(f.foot + 0.35);
            if top - sill > 2.2 * half {
                let h = Hole::new(self.arch, 0.5 * l, 2. * half, sill, top);
                body += &self.desert_false(h, limit);
            }
        }
        if let Some(h) = door {
            body += &self.desert_portal(s, &f, h, &mut solid);
        }
        Drawn { solid, trim: body }
    }

    /// A tall frame before the door that rises above its surroundings.
    fn desert_portal(&mut self, s: &Piece, f: &Form, h: Hole, solid: &mut String) -> String {
        let [plaster, trim, clay, brass, flame] =
            ["Plaster", "Trim", "Clay", "Brass", "Flame"].map(|r| self.mat(r));
        let p = s.around;
        let deep = if p.porch > 1.8 { 0.55 } else { 0.25 };
        let side = (0.5 * h.half + 0.5)
            .min(h.mid)
            .min(s.length - h.mid)
            .max(0.3);
        let half = h.half + side.min(1.6);
        let most = if p.over {
            f.band[0] - 0.4
        } else {
            f.crest + 0.7
        };
        // It rises above the wall unless that is far higher than the door.
        let top = most.min(h.top() + 3.4 * h.half + 2.4);
        let long = 2. * half;
        let arch = Hole { mid: half, ..h };
        let place = |text: &str| slide(&outwards(text, deep), h.mid - half);
        *solid += &place(&self.wall(&plaster, long, top, [0., deep + 0.02], Some(arch), 0.));
        let rim = (0.24 * h.half).clamp(0.12, 0.5);
        let mut body = String::new();
        let low = if self.place.z.abs() < 0.1 {
            -p.lift - 0.4
        } else {
            0.
        };
        for side in [-1., 1.] {
            // The painted foot runs around the portal.
            let x = [h.half + 0.02, half + 0.05].map(|v| h.mid + side * v);
            let [a, b] = [x[0].min(x[1]), x[0].max(x[1])];
            body += &block(&clay, [a, -0.02, 0.02], [b, deep + 0.05, f.foot]);
            body += &block(
                &trim,
                [a, -0.02, f.foot - 0.01],
                [b, deep + 0.075, f.foot + 0.07],
            );
        }
        if low < -0.5 {
            *solid += &block(
                &plaster,
                [h.mid - half - 0.1, -0.02, low],
                [h.mid + half + 0.1, deep + 0.35, 0.02],
            );
        } else {
            body += &block(
                &trim,
                [h.mid - half - 0.06, -0.02, low.max(-0.3)],
                [h.mid + half + 0.06, deep + 0.3, 0.02],
            );
        }
        if self.q == Quality::Blockout {
            body += &place(&self.frame(&trim, arch, -0.01, rim, [-0.05, 0.1]));
        } else {
            let drop = if h.rise > 0. {
                ((h.spring - 1.95) / h.rise).clamp(0., 0.3)
            } else {
                0.
            };
            let lobe = lobe(h, (0.13 * h.half).min(0.3));
            body += &place(&self.desert_lobes(
                &[&trim, &clay],
                arch,
                11,
                [lobe, rim, drop],
                [-0.06, 0.12],
            ));
            let band = (0.6 * rim).max(0.14);
            let (a, z) = (h.half + 1.3 * rim, h.top() + 1.3 * rim);
            if a + 1.2 * band < half && z + 1.2 * band < top - 0.3 {
                body += &place(&self.desert_frame(half, a, z, band));
                let r = 0.42 * rim;
                for side in [-1., 1.] {
                    body += &place(&self.desert_star(
                        [half + side * (a - 1.6 * r), z - 1.6 * r],
                        r,
                        0.,
                        [0., long],
                    ));
                }
            }
            let mut room = top - z - 1.2 * band;
            if room > 1.5 {
                // Blind arches fill what is left above the tiles.
                let low = z + 1.5 * band;
                let high = top - (0.8 * room).min(0.9) - 0.15;
                let tall = (high - low).min(1.5);
                let low = 0.5 * (low + high - tall);
                body += &place(&self.desert_gallery([0.25, long - 0.25], [low, low + tall]));
                room = 1.2;
            }
            if room > 0.35 {
                body += &place(&self.desert_cornice(
                    [-0.02, long + 0.02],
                    top,
                    (0.8 * room).min(0.9),
                    0.,
                ));
            }
            // Two brass lamps beside the arch.
            let z = 0.5 * (f.foot + h.spring).max(3.4);
            if half - a > 0.3 {
                for side in [-1., 1.] {
                    let x = h.mid + side * (0.5 * (half + a + band));
                    let r = 0.1;
                    let y = deep + 0.2;
                    let part = |mat: &str, line: &[[f64; 2]]| {
                        lathe(
                            mat,
                            [x, y, z],
                            &line.iter().map(|p| p.map(|v| v * r)).collect::<Vec<_>>(),
                            6,
                        )
                    };
                    body += &part(&brass, &[[0.05, -0.5], [0.8, 0.], [1., 0.2], [0.05, 0.2]]);
                    body += &part(&flame, &[[0.05, 0.2], [0.75, 0.2], [0.9, 1.4], [0.05, 1.4]]);
                    body += &part(
                        &brass,
                        &[
                            [0.05, 1.4],
                            [1.05, 1.4],
                            [0.9, 1.7],
                            [0.3, 2.3],
                            [0.1, 2.8],
                            [0.05, 2.8],
                        ],
                    );
                    body += &beam(
                        &brass,
                        [x, deep - 0.02, z + 0.3],
                        [x, y, z + 0.27],
                        0.03,
                        0.03,
                    );
                }
            }
        }
        if !p.over {
            body += &self.desert_teeth(
                [h.mid - half, h.mid + half],
                [deep - 0.3, deep + 0.02],
                top,
                1.1 * f.merlon.max(0.3),
            );
            for side in [-1., 1.] {
                body += &self.desert_ball(
                    [h.mid + side * (half - 0.16), deep - 0.14, top + 0.08],
                    0.17,
                    0.,
                );
            }
        }
        if self.place.z.abs() < 0.1 {
            let mats = [trim.as_str(), &plaster];
            self.flight(s, [h.mid, half - 0.2, deep + 0.34], mats, solid);
        }
        body
    }
    /// Around the stairs: a pierced screen between two posts, `long` metres.
    pub(super) fn desert_rail(&self, long: f64) -> String {
        let [wood, brass] = ["Wood", "Brass"].map(|r| self.mat(r));
        let mut s = String::new();
        for x in [0., long] {
            s += &block(&wood, [x - 0.06, -0.06, -0.015], [x + 0.06, 0.06, 1.02]);
            let ball = [
                [0.01, 0.],
                [0.05, 0.01],
                [0.055, 0.05],
                [0.03, 0.09],
                [0.01, 0.12],
            ];
            s += &lathe(&brass, [x, 0., 1.015], &ball, self.q.pick(5, 8, 12));
        }
        for (z, h, d) in [(0.06, 0.07, 0.03), (0.92, 0.08, 0.05)] {
            s += &block(&wood, [0., -d, z], [long, d, z + h]);
        }
        if self.q == Quality::Blockout {
            return s + &block(&wood, [0., -0.015, 0.1], [long, 0.015, 0.95]);
        }
        let n = (long / 0.42).round().max(1.);
        let line = [
            [0.05, 0.12],
            [long - 0.05, 0.12],
            [long - 0.05, 0.93],
            [0.05, 0.93],
        ];
        let cell = [long / n, 0.4];
        let mid = [0.5 * cell[0], 0.52];
        s + &screen(
            &wood,
            &|u, v, d| [u, d, v],
            &line,
            mid,
            cell,
            0.05,
            [-0.02, 0.02],
        )
    }
    /// A small dome with a brass tip on a round foot of height `neck`.
    fn desert_ball(&self, at: [f64; 3], r: f64, neck: f64) -> String {
        let [trim, tile, brass] = ["Trim", "Tile", "Brass"].map(|m| self.mat(m));
        let n = self.q.pick(6, 12, 20);
        let mut s = String::new();
        if neck > 0. {
            s += &lathe(
                &trim,
                at,
                &[
                    [0.02, 0.],
                    [1.12 * r, 0.],
                    [1.12 * r, neck],
                    [1.25 * r, neck + 0.1 * r],
                    [1.25 * r, neck + 0.26 * r],
                    [0.02, neck + 0.26 * r],
                ],
                n,
            );
        }
        let z = at[2] + neck + 0.2 * r;
        let line = [
            [0.02, 0.],
            [0.94, 0.],
            [1.05, 0.28],
            [1.04, 0.55],
            [0.88, 0.95],
            [0.58, 1.3],
            [0.26, 1.55],
            [0.02, 1.75],
        ];
        s += &lathe(&tile, [at[0], at[1], z], &line.map(|p| p.map(|v| v * r)), n);
        let tip = [
            [0.02, 0.],
            [0.1, 0.],
            [0.05, 0.14],
            [0.14, 0.26],
            [0.05, 0.4],
            [0.02, 0.75],
        ];
        s + &lathe(
            &brass,
            [at[0], at[1], z + 1.68 * r],
            &tip.map(|p| p.map(|v| v * r.max(0.3))),
            6,
        )
    }

    /// A pillar on the corner that rises above the parapet.
    pub(super) fn desert_corner(&mut self, s: &Piece) -> Drawn {
        let p = s.around;
        let h = self.size[2];
        if self.place.z < -0.1 || p.beside.iter().all(|v| hidden(*v, h)) {
            return Drawn::default();
        }
        let f = self.desert_form(&p, true);
        let [plaster, trim, clay, tile] = ["Plaster", "Trim", "Clay", "Tile"].map(|r| self.mat(r));
        let t = s.thick;
        let q = 0.13;
        let square = |mat: &str, [lo, hi, q]: [f64; 3]| {
            let [x, y] = p.beside.map(|v| {
                if hidden(v, h) || v > lo.max(0.) + 0.05 {
                    -0.01
                } else {
                    q
                }
            });
            block(mat, [-t, -t, lo], [x, y, hi])
        };
        let ([z, b], o) = (f.band, f.out);
        let ground = self.place.z.abs() < 0.1;
        let mut solid = String::new();
        let mut body = String::new();
        if ground {
            solid += &square(&plaster, [-p.lift - 0.4, 0.03, q + 0.12 + 0.09 * p.lift]);
        }
        body += &square(&clay, [0.02, f.foot, q + 0.03]);
        body += &square(&trim, [f.foot - 0.01, f.foot + 0.07, q + 0.06]);
        let mut marks = vec![f.foot];
        marks.extend(p.beside.into_iter().filter(|v| *v > f.foot && *v < z - 0.2));
        marks.push(f.roof);
        marks.sort_by(f64::total_cmp);
        for m in marks.windows(2) {
            solid += &square(&plaster, [m[0], m[1] + 0.01, q]);
        }
        for (mat, lo, hi, k) in [
            (&clay, z - 0.18 * b, z + 0.02, o),
            (&tile, z, z + b, 0.7 * o),
            (&clay, z + b - 0.02, z + 1.16 * b, o),
            (&trim, z + 1.15 * b, z + 1.5 * b, 1.7 * o),
        ] {
            body += &square(mat, [lo, hi, q + k]);
        }
        if f.merlon > 0. {
            let top = f.crest + 0.9 * f.merlon;
            body += &square(&plaster, [f.roof, top, q]);
            body += &square(&trim, [top - 0.01, top + 0.12, q + 0.07]);
            let mid = 0.5 * (q - t);
            let r = 0.36 * (t + q);
            body += &self.desert_ball([mid, mid, top + 0.11], r, 0.3 * r);
        }
        Drawn { solid, trim: body }
    }

    /// The upper side of the roof, with a dome in the middle of the largest room.
    pub(super) fn desert_roof(&mut self, s: &Piece) -> Drawn {
        let p = s.around;
        if self.roof == "open" || self.place.z < -0.1 {
            return Drawn::default();
        }
        let f = self.desert_form(&p, false);
        let out = self.half[0] + s.thick;
        let ext = p.ends.map(|e| if e == Edge::Inside { 0. } else { s.thick });
        let y = [-ext[0], s.length + ext[1]];
        let [plaster, clay] = ["Plaster", "Clay"].map(|r| self.mat(r));
        let mut body = String::new();
        match self.roof {
            "vault" => {}
            "pitched" => {
                let slope = (self.ceiling - self.top) / out;
                let far = out + (0.03 * self.size[0] + 0.3).min(self.overhang);
                let ridge = self.ceiling + (0.01 * self.size[0]).clamp(0.08, 0.3) + 0.09;
                for side in [-1., 1.] {
                    let at = |u: f64, d: f64, h: f64| [side * d, u, ridge - slope * d + h];
                    body += &self.tiles(&clay, &at, y, [0., far], out);
                }
                body += &self.ridge(&clay, [0., ridge], y);
            }
            _ => {
                let e = out - 0.02;
                body += &block(
                    &plaster,
                    [-e, y[0], f.roof - 0.02],
                    [e, y[1], f.roof + 0.03],
                );
                // The bay that holds the middle carries the dome.
                let mid = 0.5 * self.size[1] - p.bay[0] as f64 * s.length;
                let holds = -1e-6 <= mid && mid < s.length - 1e-6;
                let r = 0.29 * self.size[0].min(self.size[1]);
                if p.main && holds && r > 0.8 {
                    body += &self.desert_dome([0., mid, f.roof + 0.02], r.min(9.));
                }
            }
        }
        Drawn {
            solid: String::new(),
            trim: body,
        }
    }
    /// Eight walls with windows below a pointed dome with ribs.
    fn desert_dome(&self, at: [f64; 3], r: f64) -> String {
        let [plaster, trim, clay, tile, blue, brass] =
            ["Plaster", "Trim", "Clay", "Tile", "Blue", "Brass"].map(|m| self.mat(m));
        let n = self.q.pick(16, 32, 48);
        let tall = 0.62 * r + 0.35;
        let ring = |mat: &str, sides: usize, line: &[[f64; 2]]| lathe(mat, at, line, sides);
        let w = 1.16 * r;
        let mut s = ring(&plaster, 8, &[[0.05, 0.], [w, 0.], [w, tall], [0.05, tall]]);
        for (mat, lo, hi, q) in [
            (&clay, 0., 0.2, 1.03),
            (&clay, 0.8, 0.84, 1.025),
            (&tile, 0.835, 0.93, 1.015),
            (&clay, 0.925, 0.96, 1.025),
            (&trim, 0.955, 1.04, 1.07),
        ] {
            s += &ring(
                mat,
                8,
                &[
                    [0.05, lo * tall],
                    [q * w, lo * tall],
                    [q * w, hi * tall],
                    [0.05, hi * tall],
                ],
            );
        }
        let up = 1.03 * tall;
        // The outline swells a little above its foot.
        let line = [
            [0.96, 0.],
            [1.005, 0.12],
            [1.02, 0.28],
            [0.99, 0.46],
            [0.91, 0.64],
            [0.78, 0.82],
            [0.6, 0.99],
            [0.4, 1.13],
            [0.2, 1.24],
            [0.06, 1.31],
        ];
        let mut rows = vec![[0.05, up]];
        rows.extend(line.map(|[a, z]| [a * r, up + z * r]));
        rows.push([0.03, up + 1.33 * r]);
        s += &ring(&tile, n, &rows);
        for (lo, hi, q) in [(0., 0.06, 1.02), (0.06, 0.1, 1.035)] {
            s += &ring(
                if lo == 0. { &trim } else { &blue },
                n,
                &[
                    [0.05, up + lo * r],
                    [q * r, up + lo * r],
                    [q * r, up + hi * r],
                    [0.05, up + hi * r],
                ],
            );
        }
        let tip = [
            [0.02, 0.],
            [0.1, 0.],
            [0.05, 0.08],
            [0.12, 0.17],
            [0.05, 0.26],
            [0.08, 0.34],
            [0.03, 0.42],
            [0.02, 0.66],
        ];
        s += &ring(
            &brass,
            10,
            &tip.map(|[a, z]| [a * r, up + (1.29 + 0.8 * z) * r]),
        );
        if self.q == Quality::Blockout {
            return s;
        }
        for i in 0..8 {
            let (b, a) = libm::sincos(std::f64::consts::TAU * (i as f64 + 0.5) / 8.);
            // A window in each wall of the drum.
            let flat = w * (std::f64::consts::PI / 8.).cos();
            let half = 0.2 * r;
            let o = Hole::new("round", 0., 1.1 * half, 0.27 * tall, 0.72 * tall);
            let face = |x: f64, d: f64, z: f64| {
                [
                    at[0] + a * (flat + d) - b * x,
                    at[1] + b * (flat + d) + a * x,
                    at[2] + z,
                ]
            };
            let pane = |mat: &str, off: f64, d: f64| {
                let path = o.path(self.q.pick(4, 6, 10), off);
                let ring = |d: f64| {
                    path.iter()
                        .map(|[x, z]| face(*x, d, if *z <= o.sill { *z - off } else { *z }))
                        .collect()
                };
                loft(mat, &[ring(-0.03), ring(d)])
            };
            s += &pane(&trim, 0.09 * r, 0.02 * r + 0.01);
            s += &pane(&blue, 0., 0.03 * r + 0.015);
            // A raised rib over each corner.
            let (b, a) = libm::sincos(std::f64::consts::TAU * i as f64 / 8.);
            let k = 0.035 * r;
            let rings: Vec<_> = line
                .iter()
                .map(|[q, z]| {
                    let q = q * r;
                    let k = k.min(0.6 * q);
                    let p = |x: f64, d: f64| {
                        [
                            at[0] + a * (q + d) - b * x,
                            at[1] + b * (q + d) + a * x,
                            at[2] + up + z * r + 0.4 * d,
                        ]
                    };
                    vec![
                        p(-k, -0.05 * r),
                        p(-0.6 * k, 0.9 * k),
                        p(0.6 * k, 0.9 * k),
                        p(k, -0.05 * r),
                    ]
                })
                .collect();
            s += &loft(&trim, &rings);
        }
        s
    }

    /// A doorway with lobes in a tiled frame, or the plain wall behind stairs.
    pub(super) fn desert_doorway(&mut self, s: &Piece) -> Drawn {
        let [wall, trim, clay] = ["Wall", "Trim", "Clay"].map(|r| self.mat(r));
        let (l, h, t) = (s.length, s.height, s.thick);
        let fine = self.q != Quality::Blockout;
        let free = self.top.min(self.size[2]);
        let frieze = (0.115 * free).clamp(0.14, 1.8);
        let foot = (0.16 * free).clamp(0.3, 1.7);
        let low = free - frieze;
        let mut solid = self.wall(&wall, l, h, [0., t], s.hole, 0.);
        let mut body = String::new();
        let mut edge = [0., 0.];
        if let Some(o) = s.hole {
            let room = (o.mid - o.half).min(l - o.mid - o.half);
            let rim = (0.24 * o.half).clamp(0.1, 0.5).min(0.6 * room);
            let [a, b] = [o.mid - o.half - 0.02, o.mid + o.half + 0.02];
            solid += &block(&clay, [a, 0., -0.1], [b, t, 0.]);
            let back = if s.outside { t + 0.03 } else { t };
            if fine {
                let drop = if o.rise > 0. {
                    ((o.spring - 1.95) / o.rise).clamp(0., 0.3)
                } else {
                    0.
                };
                let lobe = lobe(o, (0.13 * o.half).min(0.3));
                body +=
                    &self.desert_lobes(&[&trim, &clay], o, 11, [lobe, rim, drop], [-0.04, back]);
            } else {
                body += &self.frame(&trim, o, -0.01, rim, [-0.04, back]);
            }
            edge = [o.half + 0.5 * rim, o.top() + rim];
            let [a, z] = [o.half, o.top()].map(|v| v + 1.35 * rim);
            let band = (0.7 * rim).max(0.12);
            if fine && a + 1.2 * band < o.half + room && z + 1.2 * band < low {
                body += &self.desert_frame(o.mid, a, z, band);
                edge = [a + 1.1 * band, z + 1.1 * band];
                let r = 0.42 * rim;
                if o.rise > 0. {
                    for side in [-1., 1.] {
                        let at = [o.mid + side * (a - 1.6 * r), z - 1.6 * r];
                        body += &self.desert_star(at, r, 0., [0., l]);
                    }
                }
            }
        }
        let flanks = s.hole.map_or(vec![[0., l]], |o| {
            vec![[0., o.mid - edge[0]], [o.mid + edge[0], l]]
        });
        let whole = edge[1] <= low;
        // The tiles of a whole end wall would fill a scene in the finest quality.
        let fine = self.q;
        if s.end && fine == Quality::Hero {
            self.q = Quality::Standard;
        }
        for x in flanks.into_iter().filter(|x| x[1] - x[0] > 0.02) {
            body += &self.desert_dado(x, foot);
            if !whole {
                body += &self.desert_cornice(x, free, frieze, 0.);
            }
        }
        if whole {
            body += &self.desert_cornice([0., l], free, frieze, 0.);
        }
        self.q = fine;
        Drawn { solid, trim: body }
    }
}
