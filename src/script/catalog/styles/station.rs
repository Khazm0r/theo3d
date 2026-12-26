//! Off-white plates with chamfered corners over dark joints, bulkhead rings
//! with strips of light, wide windows, and hatches with sliding leaves. The
//! far end is a control wall around a coloured hatch.
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "station",
    prefix: "ThStation",
    arch: "flat",
    roof: "flat",
    windows: "tall",
    bay: 0.34,
    columns: 16.,
    thick: [0.05, 0.5, 1.8],
    lamp: ("eef3ff", 0.95),
    materials: r#"mat ThStationPanel dcd9d0 detail=plain edges=.3 dirt=.2 streaks=.2 rough=.46 smooth=24
mat ThStationShade 8d9396 detail=plain rough=.56 metal=.1 smooth=24
mat ThStationFrame 2c3136 detail=plain rough=.62 metal=.1 smooth=24
mat ThStationFloor 5d6367 detail=plain rough=.38 metal=.2 smooth=24
mat ThStationMetal aeb3b7 detail=metal bump=.2 rough=.32 metal=.4 smooth=40
mat ThStationAccent c4501c detail=plain rough=.5 smooth=24
mat ThStationScreen 0b2a38 glow=.012,.075,.11 rough=.3
mat ThStationSoft 71899a glow=.1,.17,.22 rough=.6
mat ThStationLight dcecff glow=1.6,2.05,2.4 rough=.4"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.station_doorway(s)),
        facade: Some(|k, s| k.station_facade(s)),
        corner: Some(|k, s| k.station_corner(s)),
        eaves: Some(|k, s| k.station_shoulder(s)),
        gable: Some(|k, s| k.station_shoulder(s)),
        roof: Some(|k, s| k.station_roof(s)),
        below: Some(|k, s| k.station_keel(s)),
        rail: Some(|k, l| k.station_rail(l)),
        side: Some(|k, d| k.station_side(d)),
        steps: Some(|k, s, n| k.station_steps_trim(s, n)),
        ..Hooks::NONE
    },
};

type Flat = [f64; 2];

fn distance([a, b]: Flat, [c, d]: Flat) -> f64 {
    ((c - a) * (c - a) + (d - b) * (d - b)).sqrt()
}

/// A plane with its own axes. U runs to the side, V upwards on a wall, and
/// their product points into the room.
#[derive(Clone, Copy)]
struct Field {
    o: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
}
const UPRIGHT: Field = Field {
    o: [0.; 3],
    u: [1., 0., 0.],
    v: [0., 0., 1.],
};
impl Field {
    /// Between two points in Y and Z, along X, with the distance between them.
    fn slope(a: Flat, b: Flat) -> (Self, f64) {
        let l = distance(a, b);
        let v = [0., (b[0] - a[0]) / l, (b[1] - a[1]) / l];
        let o = [0., a[0], a[1]];
        (Self { o, v, ..UPRIGHT }, l)
    }
    /// The same plane further in the room.
    fn raised(self, d: f64) -> Self {
        let o = self.at([0.; 2], d);
        Self { o, ..self }
    }
    /// A quarter turn, so that U runs upwards.
    fn turned(self) -> Self {
        let (u, v) = (self.v, self.u.map(|x| -x));
        Self { u, v, ..self }
    }
    fn at(&self, [a, b]: Flat, d: f64) -> [f64; 3] {
        let (u, v) = (self.u, self.v);
        std::array::from_fn(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            self.o[i] + a * u[i] + b * v[i] + d * (u[j] * v[k] - u[k] * v[j])
        })
    }
    /// A plate with a bevelled front.
    fn plate(&self, mat: &str, line: &[Flat], [back, front]: Flat, bevel: f64) -> String {
        let ring = |off: f64, d: f64| {
            let line = shift(line, off, true);
            line.into_iter().map(|p| self.at(p, d)).collect::<Vec<_>>()
        };
        // A thin plate has no room for the whole bevel.
        let bevel = if front > back {
            bevel.min(0.8 * (front - back))
        } else {
            bevel
        };
        let mut rings = vec![ring(0., back)];
        if bevel > 0. {
            rings.push(ring(0., front - bevel));
        }
        rings.push(ring(-bevel, front));
        loft(mat, &rings)
    }
    /// A plate whose sides are nothing but its bevel from `back` to `front`, for
    /// places where only a narrow joint shows them.
    fn cover(&self, mat: &str, line: &[Flat], [back, front]: Flat, bevel: f64) -> String {
        let ring = |off: f64, d: f64| {
            let line = shift(line, off, true);
            line.into_iter().map(|p| self.at(p, d)).collect::<Vec<_>>()
        };
        loft(mat, &[ring(0., back), ring(-bevel, front)])
    }
    /// A strip on a wall that hides its back, which is only an edge.
    fn inlay(&self, mat: &str, u: Flat, v: Flat, d: Flat) -> String {
        self.rail(mat, u, &wedge(v, d))
    }
    /// A strip with square edges.
    fn strip(&self, mat: &str, u: Flat, v: Flat, d: Flat) -> String {
        self.plate(mat, &tile(u, v, [0.; 4]), d, 0.)
    }
    /// A section of heights and distances, drawn along U.
    fn rail(&self, mat: &str, u: Flat, section: &[Flat]) -> String {
        let ring = |u: f64| section.iter().map(|[v, d]| self.at([u, *v], *d)).collect();
        loft(mat, &[ring(u[0]), ring(u[1])])
    }
    /// A section of distances outwards and forwards, led along a line.
    fn mould(&self, mat: &str, line: &[Flat], section: &[Flat], closed: bool) -> String {
        let lines: Vec<_> = section
            .iter()
            .map(|[off, d]| (shift(line, *off, closed), *d))
            .collect();
        let rings: Vec<Vec<_>> = (0..line.len())
            .map(|i| lines.iter().map(|(l, d)| self.at(l[i], *d)).collect())
            .collect();
        let s = loft(mat, &rings);
        if closed {
            format!("{} caps=closed\n", s.trim_end())
        } else {
            s
        }
    }
}
/// A box in U and V of a moulding.
fn bar([a, b]: Flat, [c, d]: Flat) -> [Flat; 4] {
    [[a, c], [a, d], [b, d], [b, c]]
}
/// The same without the side that a wall hides.
fn wedge([a, b]: Flat, [c, d]: Flat) -> [Flat; 3] {
    [[0.5 * (a + b), c], [a, d], [b, d]]
}
fn pipe(mat: &str, points: &[[f64; 3]], r: f64, sides: usize) -> String {
    let r = neat(r);
    let line: Vec<_> = points.iter().map(|p| format!("{},{r}", show(*p))).collect();
    format!("  tube {mat} {} steps=1 sides={sides}\n", line.join(" "))
}

/// Moves a line to its right, which is the outside of a line that turns left.
fn shift(line: &[Flat], off: f64, closed: bool) -> Vec<Flat> {
    let n = line.len();
    let side = |i: usize| {
        let ([a, b], [c, d]) = (line[i % n], line[(i + 1) % n]);
        let l = distance([a, b], [c, d]);
        [(d - b) / l, (a - c) / l]
    };
    (0..n)
        .map(|i| {
            let p = if i > 0 || closed {
                side(i + n - 1)
            } else {
                side(0)
            };
            let q = if i + 1 < n || closed { side(i) } else { p };
            let k = off / (1. + p[0] * q[0] + p[1] * q[1]);
            [
                line[i][0] + k * (p[0] + q[0]),
                line[i][1] + k * (p[1] + q[1]),
            ]
        })
        .collect()
}
/// A rectangle whose corners are cut, from the lower left to the upper left.
fn tile([a, b]: Flat, [c, d]: Flat, cut: [f64; 4]) -> Vec<Flat> {
    let corners = [
        ([a, c], [0., 1.], [1., 0.]),
        ([b, c], [-1., 0.], [0., 1.]),
        ([b, d], [0., -1.], [-1., 0.]),
        ([a, d], [1., 0.], [0., -1.]),
    ];
    let mut line = vec![];
    for ((p, from, to), k) in corners.into_iter().zip(cut) {
        line.push([p[0] + k * from[0], p[1] + k * from[1]]);
        if k > 0. {
            line.push([p[0] + k * to[0], p[1] + k * to[1]]);
        }
    }
    line
}
/// The corners of a rectangle, each with its way inwards in U and V.
fn corners([a, b]: Flat, [c, d]: Flat) -> [[Flat; 2]; 4] {
    let ([a, b], [c, d]) = ([[a, 1.], [b, -1.]], [[c, 1.], [d, -1.]]);
    [[a, c], [b, c], [b, d], [a, d]]
}
/// Cells of about `size` with a gap around each: an even or odd one, then
/// its range to the side and upwards.
fn cells([a, b]: Flat, [c, d]: Flat, size: Flat, gap: f64) -> Vec<(bool, Flat, Flat)> {
    let count = |l: f64, s: f64| (l / s).round().clamp(1., 5.) as usize;
    let (nu, nv) = (count(b - a, size[0]), count(d - c, size[1]));
    let [w, l] = [(b - a) / nu as f64, (d - c) / nv as f64];
    let part = |a: f64, w: f64, i: usize| [a + i as f64 * w + gap, a + (i + 1) as f64 * w - gap];
    (0..nu * nv)
        .map(|k| (k / nv, k % nv))
        .map(|(i, j)| ((i + j) % 2 == 0, part(a, w, i), part(c, l, j)))
        .collect()
}
/// The part of a convex outline on one side of a level or upright line,
/// without edges shorter than `least`, which have no room for a bevel.
fn cut(line: &[Flat], [axis, keep]: [i32; 2], at: f64, least: f64) -> Vec<Flat> {
    let far = |p: &Flat, q: &Flat| distance(*p, *q) > least;
    let height = |p: &Flat| f64::from(keep) * (p[axis as usize] - at);
    let mut out: Vec<Flat> = vec![];
    for (i, a) in line.iter().enumerate() {
        let b = &line[(i + 1) % line.len()];
        let (f, g) = (height(a), height(b));
        let k = f / (f - g);
        let between = [a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1])];
        for (p, here) in [(*a, f >= 0.), (between, f * g < 0.)] {
            if here && out.last().is_none_or(|q| far(q, &p)) {
                out.push(p);
            }
        }
    }
    while out.len() > 1 && !far(&out[0], &out[out.len() - 1]) {
        out.pop();
    }
    out
}

/// An opening with chamfered or round corners. A door has none at the floor.
#[derive(Clone, Copy)]
struct Port {
    mid: f64,
    half: f64,
    low: f64,
    top: f64,
    up: Flat,
    down: Option<Flat>,
    arc: bool,
    /// Steps of a round corner.
    n: usize,
}
impl Port {
    /// The technical reading of an arch: a porthole, short chamfers, or a
    /// steep frame for a door and a long hexagon for a window.
    fn new(o: Hole, arch: &str, door: bool, n: usize) -> Self {
        let tall = o.top() - o.sill;
        let arc = arch == "round";
        let (up, down) = match arch {
            "round" => ([o.half, o.rise], [o.half, o.rise]),
            "pointed" if door => ([0.62 * o.half, o.rise], [0.; 2]),
            "pointed" => ([0.6 * o.half, o.half], [0.6 * o.half, o.half]),
            _ => {
                let c = (0.34 * o.half).min(0.2 * tall);
                ([c, c], [c, c])
            }
        };
        let most = if arc { 0.44 } else { 0.34 };
        let fit = |[x, z]: Flat| [x, z.min(most * tall)];
        Self {
            mid: o.mid,
            half: o.half,
            low: o.sill,
            top: o.top(),
            up: if door { up } else { fit(up) },
            down: (!door).then(|| fit(down)),
            arc,
            n,
        }
    }
    /// From the wall to the head, as distances from the corner.
    fn corner(&self, [x, z]: Flat) -> Vec<Flat> {
        let n = if self.arc { self.n } else { 1 };
        (0..=n)
            .map(|i| {
                let f = i as f64 / n as f64;
                if self.arc {
                    let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_2 * f);
                    [x * (1. - c), z * (1. - s)]
                } else {
                    [x * f, z * (1. - f)]
                }
            })
            .collect()
    }
    /// Up on the right, over the head and down on the left.
    fn line(&self) -> Vec<Flat> {
        let (m, a) = (self.mid, self.half);
        let half = |c: Flat, z: f64, up: f64| -> Vec<Flat> {
            let mut line = self.corner(c);
            if c[0] < a - 1e-6 {
                line.push([a, 0.]);
            }
            line.iter().map(|q| [a - q[0], z + up * q[1]]).collect()
        };
        let both = |right: Vec<Flat>| -> Vec<Flat> {
            let left = right.iter().rev().skip(1).map(|q| [m - q[0], q[1]]);
            let left: Vec<_> = left.collect();
            right.iter().map(|q| [m + q[0], q[1]]).chain(left).collect()
        };
        let head = both(half(self.up, self.top, -1.));
        let Some(c) = self.down else {
            let mut line = vec![[m + a, self.low]];
            line.extend(head);
            line.push([m - a, self.low]);
            return line;
        };
        let foot = both(half(c, self.low, 1.));
        head.into_iter().chain(foot.into_iter().rev()).collect()
    }
    /// The width of the frame around a window or a niche.
    fn rim(&self, h: &Hull) -> f64 {
        let most = (0.3 * self.half).min(0.2 * (self.top - self.low));
        (0.9 * h.rib).clamp(0.05, 0.3).min(most)
    }
    /// The head above a place beside the middle.
    fn head(&self, x: f64) -> f64 {
        let k = (x.abs() - self.half + self.up[0]).max(0.) / self.up[0];
        let z = if self.arc {
            1. - (1. - k * k).max(0.).sqrt()
        } else {
            k
        };
        self.top - z * self.up[1]
    }
    /// Pieces between the corners and a rectangle around them, each as pairs
    /// of a point at the opening and one above or below it.
    fn corners(&self, u: Flat, v: Flat) -> Vec<Vec<[Flat; 2]>> {
        let mut all = vec![];
        for (z, edge, k, c) in [
            (self.top, v[1], -1., Some(self.up)),
            (self.low, v[0], 1., self.down),
        ] {
            let Some(c) = c else { continue };
            for (out, side) in [(u[1], 1.), (u[0], -1.)] {
                let mut line = vec![];
                if (out - self.mid).abs() > self.half + 1e-6 {
                    line.push([out, z + k * c[1]]);
                }
                let x = |q: f64| self.mid + side * (self.half - q);
                line.extend(self.corner(c).iter().map(|q| [x(q[0]), z + k * q[1]]));
                if c[0] < self.half - 1e-6 {
                    line.push([self.mid, z]);
                }
                all.push(line.into_iter().map(|p| [p, [p[0], edge]]).collect());
            }
        }
        all
    }
    /// The solid wall around it, with boxes that leave the way free.
    fn wall(&self, mat: &str, l: f64, h: f64, [f, t]: Flat) -> String {
        let [a, b] = [self.mid - self.half, self.mid + self.half];
        let v = [self.low - 0.02, self.top + 0.02];
        let mut s = block(mat, [0., f, 0.], [a, t, h]) + &block(mat, [b, f, 0.], [l, t, h]);
        s += &block(mat, [a, f, v[1]], [b, t, h]);
        if self.down.is_some() {
            s += &block(mat, [a, f, 0.], [b, t, v[0]]);
        }
        for piece in self.corners([a, b], v) {
            let ring = |[p, q]: &[Flat; 2]| {
                vec![
                    [p[0], f, p[1]],
                    [p[0], t, p[1]],
                    [q[0], t, q[1]],
                    [q[0], f, q[1]],
                ]
            };
            let rings: Vec<_> = piece.iter().map(ring).collect();
            // The level part is a piece of its own, or its box would hang as
            // low as the corner.
            let last = rings.len() - 1;
            let level = (piece[last][0][1] - piece[last - 1][0][1]).abs() < 1e-6;
            let k = if level { last - 1 } else { last };
            s += &loft(mat, &rings[..=k]);
            if level {
                s += &loft(mat, &rings[k..]);
            }
        }
        s
    }
}

/// Dimensions and materials that several parts of a station share.
struct Hull {
    /// The recess of the walls behind the free width.
    recess: f64,
    /// The slanted foot: its reach into the room, its height, the toe below.
    reach: f64,
    foot: f64,
    toe: f64,
    /// The slant below the ceiling: where it starts and how far it reaches.
    neck: f64,
    lean: f64,
    /// The level of the ceiling plates.
    ceiling: f64,
    /// Half the width of a ring and how far it stands before the plates.
    rib: f64,
    proud: f64,
    joint: f64,
    bevel: f64,
    /// The step between layers, wide enough to stay clear from afar.
    lift: f64,
    fine: bool,
    /// Plates whose edges are seen from the side.
    edges: bool,
    panel: String,
    shade: String,
    frame: String,
    metal: String,
    accent: String,
    screen: String,
    soft: String,
    light: String,
}

impl Kit<'_> {
    pub(super) fn station(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let fine = self.q != Quality::Blockout;
        match self.roof {
            "pitched" => {
                // Lifted until the eaves stay above the named height.
                let [panel, frame] = ["Panel", "Frame"].map(|r| self.mat(r));
                self.pitched(&panel, &frame, &panel, 0.02 * height + 0.1);
            }
            "vault" | "open" => {}
            roof => {
                let deep = (0.055 * width).min(0.15 * height).clamp(0.3, 1.8);
                let ceiling = self.station_hull().ceiling;
                self.top = ceiling + if roof == "beams" { deep } else { 0.06 };
            }
        }
        self.ceiling = self.ceiling.max(self.top);
        let h = self.station_hull();
        self.station_walls(&h);
        self.station_ends(&h);
        self.slab(&if fine {
            h.frame.clone()
        } else {
            self.mat("Floor")
        });
        self.station_floor(&h);
        self.station_rings(&h);
        if self.columns > 0 {
            self.station_columns(&h);
        }
        match self.roof {
            "vault" => self.station_vault(&h),
            "pitched" => {}
            "open" if self.place.covered => self.station_ceiling(&h),
            "open" => self.coping(&h.frame, 0.02 * height, 0.05),
            _ => {
                let out = self.half[0] + t;
                let z = [self.top, self.top + (0.025 * width).clamp(0.2, 0.8)];
                let body = block(&h.frame, [-out, 0., z[0]], [out, bay, z[1]]);
                self.model("Roof", true, &body);
                self.bays("Roof", 0., 0.);
                self.cap(&h.frame, z[0], z[1]);
                self.station_ceiling(&h);
            }
        }
        let body = self.station_lamp(&h);
        self.fixtures(&body);
    }

    /// The measures of a room whose upper edge is known.
    fn station_hull(&self) -> Hull {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let fine = self.q != Quality::Blockout;
        let module = width.min(1.7 * height);
        // Half of the last ring stays inside the end wall.
        let rib = (0.052 * bay).clamp(0.08, 0.46).min(0.5 * t);
        // A ring in a narrow bay is never deeper than wide.
        let proud = (0.016 * module).clamp(0.06, 0.4).min(1.8 * rib);
        let recess = (0.4 * t).min(0.12 * height);
        // How far the slant below the ceiling reaches down and inwards. The
        // rings end at the named height, the plates lie higher.
        let slant = (0.13 * height).clamp(0.24, 3.);
        let (ceiling, neck, lean) = match self.roof {
            "pitched" => (self.top, 0., 0.),
            "vault" => (height, 1.1 * recess, 0.),
            // Plates below the floor of the next storey.
            "open" if self.place.covered => (height - 0.02, 0., 0.),
            "open" => (height, 0., 0.),
            _ => (height + proud, slant, (0.045 * width).min(0.9 * slant)),
        };
        Hull {
            recess,
            reach: (0.014 * width).clamp(0.03, 0.4),
            foot: (0.1 * height).clamp(0.2, 1.4).min(0.24 * self.top),
            toe: (0.014 * height).clamp(0.06, 0.16),
            neck: self.top.min(ceiling) - neck,
            lean,
            ceiling,
            rib,
            proud,
            joint: (0.0028 * module).clamp(0.012, 0.06),
            bevel: if fine {
                0.0016 * module.clamp(4., 19.)
            } else {
                0.
            },
            lift: (0.0006 * module).clamp(0.007, 0.02),
            fine,
            edges: false,
            panel: self.mat("Panel"),
            shade: self.mat("Shade"),
            frame: self.mat("Frame"),
            metal: self.mat("Metal"),
            accent: self.mat("Accent"),
            screen: self.mat("Screen"),
            soft: self.mat("Soft"),
            light: self.mat("Light"),
        }
    }

    /// Plates in rows with dark joints. Some carry a second plate or slots.
    fn station_tiles(&mut self, f: &Field, u: Flat, v: Flat, size: Flat, h: &Hull) -> String {
        let mut s = String::new();
        if (u[1] - u[0]).min(v[1] - v[0]) < 4. * h.joint {
            return s;
        }
        let cells = cells(u, v, size, 0.5 * h.joint);
        let bolts = self.q == Quality::Hero && cells.len() < 5;
        // From below one looks into the joints of a ceiling. On a wall the fine
        // edge of light around a plate counts more.
        let above = f.u[2] == 0. && f.v[2] == 0.;
        for (even, u, v) in cells {
            let small = (u[1] - u[0]).min(v[1] - v[0]);
            let cut = |k: f64| if even { [0., k, 0., k] } else { [k, 0., k, 0.] };
            let (k, e) = (0.1 * small, 0.13 * small);
            let bevel = h.bevel.min(k);
            let kind = self.rng.unit();
            let mat = if kind < 0.14 { &h.shade } else { &h.panel };
            let line = tile(u, v, cut(1.2 * k));
            s += &if h.fine && !h.edges {
                f.cover(mat, &line, [if above { -0.05 } else { -bevel }, 0.], bevel)
            } else {
                f.plate(mat, &line, [-0.05, 0.], bevel)
            };
            if !h.fine || e < 0.05 {
                continue;
            }
            let inner = |g: f64| [u, v].map(|[a, b]| [a + e + g, b - e - g]);
            let [p, q] = inner(0.);
            if kind > 0.82 {
                s += &self.station_slots(f, p, q, h);
            } else if kind > 0.3 {
                s += &f.plate(&h.frame, &tile(p, q, cut(k)), [-0.01, h.lift], 0.);
                let [p, q] = inner(0.6 * h.joint);
                let top = 2. * h.lift + bevel;
                // One slant from the plate below up to the front.
                s += &f.cover(mat, &tile(p, q, cut(k)), [h.lift, top], bevel);
                let r = 0.09 * e;
                for [a, b] in corners(p, q).into_iter().filter(|_| bolts) {
                    let [a, b] = [a, b].map(|[x, side]| x + side * 0.9 * e);
                    let line: [Flat; 6] = std::array::from_fn(|i| {
                        let (q, p) = libm::sincos(std::f64::consts::FRAC_PI_3 * i as f64);
                        [a + r * p, b + r * q]
                    });
                    s += &f.plate(&h.metal, &line, [0., top + 0.3 * r + h.lift], 0.);
                }
            }
        }
        s
    }
    /// A dark field behind slanted blades.
    fn station_slots(&self, f: &Field, u: Flat, v: Flat, h: &Hull) -> String {
        // Long fields only carry them in the middle.
        let (l, m) = (u[1] - u[0], 0.5 * (v[0] + v[1]));
        let tall = (v[1] - v[0]).min(1.6 * l);
        let v = [m - 0.5 * tall, m + 0.5 * tall];
        let k = 0.12 * l.min(tall);
        let mut s = f.plate(&h.frame, &tile(u, v, [k; 4]), [-0.01, h.lift], 0.);
        let u = [u[0] + 1.1 * k, u[1] - 1.1 * k];
        let v = [v[0] + 0.7 * k, v[1] - 0.7 * k];
        let most = self.q.pick(3., 6., 7.);
        let n = ((v[1] - v[0]) / (3.2 * h.joint)).round().clamp(2., most);
        let step = (v[1] - v[0]) / n;
        let high = (0.14 * step).max(1.5 * h.lift);
        for i in 0..n as usize {
            let z = v[0] + (i as f64 + 0.5) * step;
            let blade = [[-0.3, 0.], [0.3, high], [-0.12, high]];
            s += &f.rail(
                &h.shade,
                u,
                &blade.map(|[v, d]| [z + v * step, 0.6 * h.lift + d]),
            );
        }
        s
    }
    /// Plates between the corners of an opening and a square surround.
    fn station_corners(&self, f: &Field, p: Port, u: Flat, v: Flat, h: &Hull) -> String {
        let j = 0.5 * h.joint;
        let mut s = String::new();
        for piece in p.corners([u[0] + j, u[1] - j], [v[0] + j, v[1] - j]) {
            let ring = |[p, q]: &[Flat; 2]| {
                let line = [(p, -0.05), (p, 0.), (q, 0.)];
                line.map(|(p, d)| f.at(*p, d)).to_vec()
            };
            s += &loft(&h.shade, &piece.iter().map(ring).collect::<Vec<_>>());
        }
        s
    }

    /// The walls of one bay: a slanted foot, then a window or a niche.
    fn station_walls(&mut self, h: &Hull) {
        let (bay, t, top) = (self.bay, self.thick, self.top);
        let y = h.recess;
        let back = y + 0.06;
        let clear = bay - 2. * h.rib;
        // Without a window the same frame holds a niche.
        let blind = self.windows == "none";
        let z = top.min(self.size[2]);
        let sill = if self.windows == "high" {
            0.52 * z
        } else {
            (0.17 * z).clamp(0.55, 2.6).min(0.34 * z)
        };
        // Low halls get narrower windows instead of slits.
        let tall = 0.77 * z - sill;
        // Close to each other they leave more wall between them.
        let share = (0.46 + 0.7 * bay / z).clamp(0.52, 0.76);
        let wide = (share * clear).min(1.45 * tall);
        let port = (tall > 0.3 && wide > 0.3).then(|| {
            let arch = if self.arch == "round" {
                "round"
            } else {
                "flat"
            };
            let hole = Hole::new(arch, 0.5 * bay, wide, sill, sill + tall);
            Port::new(hole, self.arch, false, self.q.pick(3, 6, 10))
        });
        self.light = port.filter(|_| !blind).map(|p| Hole {
            mid: p.mid,
            half: p.half,
            sill: p.low,
            spring: p.top,
            rise: 0.,
            point: 0.,
        });
        let plain = |y: Flat| block(&h.frame, [0., y[0], 0.], [bay, y[1], top]);
        let deep = back + 0.35 * (t - back);
        let mut s = match port {
            Some(p) if blind => p.wall(&h.frame, bay, top, [back, deep + 0.01]) + &plain([deep, t]),
            Some(p) => p.wall(&h.frame, bay, top, [back, t]),
            None => plain([back, t]),
        };
        s += &self.station_foot([0., bay], h);
        self.model("Bay", true, &s);
        self.sides("Bay");

        let wall = UPRIGHT.raised(-y);
        let depth = if blind { deep } else { t } - y;
        // Two sets of plates take turns.
        let [x, y] = self.half;
        for (i, part) in ["Panels", "Plates"].into_iter().enumerate() {
            let body = self.station_cladding(&wall, port, depth, blind, h);
            self.model(part, false, &body);
            let (n, first) = ((self.bays + 1 - i) / 2, y - i as f64 * bay);
            if n > 0 {
                self.text += &self.site.row(part, n, x, first, -2. * bay, -90.);
                self.text += &self.site.row(part, n, -x, -first, 2. * bay, 90.);
            }
        }
        let Some(p) = port else { return };
        let body = if blind {
            self.station_niche(&wall, p, depth, h)
        } else {
            self.station_struts(&wall, p, depth, h)
        };
        self.model("Grid", false, &body);
        self.sides("Grid");
        if self.glass && !blind {
            let y = h.recess + 0.62 * depth;
            self.model("Glass", false, &plate("ThGlass", &p.line(), [y, y + 0.02]));
            self.sides("Glass");
        }
    }
    /// The slanted foot is solid too.
    fn station_foot(&self, u: Flat, h: &Hull) -> String {
        let (foot, l) = Field::slope([-h.reach, h.toe], [h.recess, h.foot]);
        let [_, b, c] = foot.at([0., l], -0.045);
        let a = 0.07 - h.reach;
        let low = c - (b - a) * foot.v[2] / foot.v[1];
        let body = [
            [0., -a],
            [0., -h.recess - 0.08],
            [c, -h.recess - 0.08],
            [c, -b],
            [low, -a],
        ];
        UPRIGHT.rail(&h.frame, u, &body)
    }
    /// The slant below a flat ceiling with plates of a given length.
    fn station_slant(&mut self, all: Flat, x: Flat, size: f64, h: &Hull) -> String {
        let top = self.top.min(h.ceiling);
        let (slant, l) = Field::slope([h.recess, h.neck], [-h.lean, top]);
        let body = [
            [0., -0.045],
            [l, -0.045],
            [l, -0.3 * l],
            [0.3 * l, -0.4 * l],
        ];
        slant.rail(&h.frame, all, &body)
            + &self.station_tiles(&slant, x, [0.5 * h.joint, l], [size, l], h)
    }
    /// Everything in front of the solid wall of one bay but the window.
    fn station_cladding(
        &mut self,
        wall: &Field,
        port: Option<Port>,
        depth: f64,
        blind: bool,
        h: &Hull,
    ) -> String {
        let bay = self.bay;
        let clear = bay - 2. * h.rib;
        let (all, x) = ([0., bay], [h.rib, bay - h.rib]);
        // A line of light above the floor.
        let toe = UPRIGHT.raised(h.reach - 0.07);
        let mut s = String::new();
        for (mat, k, d) in [
            (&h.soft, [0.25, 0.8], 0.006),
            (&h.light, [0.4, 0.65], 0.012),
        ] {
            s += &toe.inlay(mat, x, k.map(|k| k * h.toe), [-0.03, d]);
        }
        let half = 0.5 * clear;
        let (foot, l) = Field::slope([-h.reach, h.toe], [h.recess, h.foot]);
        s += &self.station_tiles(&foot, x, [0., l - 0.5 * h.joint], [half, l], h);
        if !matches!(self.roof, "open" | "pitched") {
            s += &self.station_slant(all, x, half, h);
        }
        let zone = [h.foot, h.neck];
        let mut spans = vec![(x, zone)];
        if let Some(p) = port {
            let rim = p.rim(h);
            let line = p.line();
            let out = -depth - 0.015;
            let section = [
                [-0.35 * rim, out],
                [-0.35 * rim, 0.2 * rim],
                [-0.05 * rim, 0.5 * rim],
                [0.7 * rim, 0.5 * rim],
                [rim, 0.2 * rim],
                [rim, out],
            ];
            // The last corner only shows outside of a single hall.
            let n = if blind || self.housed() { 5 } else { 6 };
            s += &wall.mould(&h.frame, &line, &section[..n], true);
            if !blind {
                // A lighter reveal catches the light from outside.
                let (a, b) = (-0.75 * depth, -0.3 * rim);
                let section = [[-0.95 * rim, a], [-0.5 * rim, -0.02], [b, -0.02], [b, a]];
                s += &wall.mould(&h.panel, &line, &section, true);
            }
            let u = [p.mid - p.half - rim, p.mid + p.half + rim];
            let v = [p.low - rim, p.top + rim];
            s += &self.station_corners(wall, p, u, v, h);
            spans = vec![
                ([x[0], u[0]], zone),
                ([u[1], x[1]], zone),
                (u, [zone[0], v[0]]),
                (u, [v[1], zone[1]]),
            ];
        }
        let size = [0.4 * clear, (0.3 * (h.neck - h.foot)).min(2. * clear)];
        for (u, v) in spans {
            s += &self.station_tiles(wall, u, v, size, h);
        }
        if !h.fine {
            return s;
        }
        // A handrail between the rings, and two conduits that pass them.
        let z = port.map_or(1., |p| (p.low - 0.05 * clear - 0.12).min(1.05));
        if z > h.foot.max(0.5) + 0.1 {
            let [a, b] = [x[0] + 0.1 * clear, x[1] - 0.1 * clear];
            let line = [(a, -0.01), (a + 0.05, 0.075), (b - 0.05, 0.075), (b, -0.01)];
            s += &pipe(&h.metal, &line.map(|(x, d)| wall.at([x, z], d)), 0.018, 8);
            let line = tile([a + 0.1, b - 0.1], [z - 0.05, z + 0.05], [0.04; 4]);
            s += &wall.plate(&h.accent, &line, [-0.01, 0.016 + 2. * h.bevel], 0.);
        }
        let r = 0.2 * h.proud;
        let room = h.neck - port.map_or(h.foot, |p| p.top + p.rim(h));
        if self.roof != "pitched" && room > 9. * r {
            let sides = self.q.pick(6, 8, 14);
            let z = [h.neck - 2.5 * r, h.neck - 5.5 * r];
            for (mat, z, r) in [(&h.metal, z[0], r), (&h.shade, z[1], 0.8 * r)] {
                s += &pipe(mat, &all.map(|x| wall.at([x, z], 1.7 * r)), r, sides);
            }
            for k in [0.22, 0.78] {
                let u = [k * bay - 0.8 * r, k * bay + 0.8 * r];
                s += &wall.strip(
                    &h.frame,
                    u,
                    [z[1] - 1.6 * r, z[0] + 1.6 * r],
                    [-0.01, 2.2 * r],
                );
            }
        }
        s
    }
    /// Struts in a window: two posts and a level bar.
    fn station_struts(&self, f: &Field, p: Port, depth: f64, h: &Hull) -> String {
        let w = (0.045 * p.half).clamp(0.02, 0.14);
        let f = f.raised(-0.8 * depth);
        let strut = |f: Field, u: Flat, v: f64, w: f64| {
            let half = [[1., 0.], [1., 1.8], [0.4, 3.]];
            let mut line = half.map(|[x, d]| [v + x * w, d * w]).to_vec();
            line.extend(half.iter().rev().map(|[x, d]| [v - x * w, d * w]));
            f.rail(&h.frame, u, &line)
        };
        let mut s = String::new();
        for x in [-0.36 * p.half, 0.36 * p.half] {
            let u = [p.low - 0.01, p.head(x) + 0.01];
            s += &strut(f.turned(), u, -p.mid - x, w);
        }
        // A very tall window needs more than one level bar.
        let tall = p.top - p.low;
        let n = (tall / (5. * p.half)).round().clamp(1., 6.);
        let u = [p.mid - p.half - 0.01, p.mid + p.half + 0.01];
        for i in 0..n as usize {
            let z = p.top - p.up[1].max(0.3 * tall / n) - i as f64 * tall / n;
            s += &strut(f, u, z, 0.8 * w);
        }
        s
    }
    /// The inside of a niche: a service panel that floats before light.
    fn station_niche(&mut self, f: &Field, p: Port, depth: f64, h: &Hull) -> String {
        let line = p.line();
        let tall = p.top - p.low;
        let gap = (0.35 * p.rim(h) + 0.09 * p.half)
            .clamp(0.04, 0.3)
            .min(0.15 * tall.min(2. * p.half));
        let mut s = String::new();
        for (mat, u, d) in [(&h.soft, [1.2, 0.6], 0.01), (&h.light, [0.84, 0.72], 0.02)] {
            let section = bar(u.map(|k| -k * gap), [-depth - 0.02, d - depth]);
            s += &f.mould(mat, &line, &section, true);
        }
        let d = [-0.75 * depth, -0.45 * depth];
        s += &f.plate(&h.shade, &shift(&line, -gap, true), d, h.bevel);
        // The largest field that stays inside the corners.
        let [cx, cz] = p.down.unwrap_or_default();
        let [i, k] = if p.arc { [0.31, 0.31] } else { [0.4, 0.7] };
        let a = p.half - gap - i * cx - h.joint;
        let u = [p.mid - a, p.mid + a];
        let v = [p.low + gap + k * cz, p.top - gap - k * p.up[1]];
        if v[1] - v[0] > 8. * h.joint {
            let f = f.raised(d[1] + 0.05);
            let z = v[0] + 0.36 * (v[1] - v[0]);
            let b = 0.03 * (v[1] - v[0]);
            s += &self.station_tiles(&f, u, [v[0], z - b], [0.7 * p.half, tall], h);
            s += &f.strip(&h.accent, u, [z - 0.4 * b, z + 0.4 * b], [-0.06, -0.02]);
            let size = [p.half, 0.5 * (v[1] - z)];
            s += &self.station_tiles(&f, u, [z + b, v[1]], size, h);
        }
        s
    }

    /// The cross-section at the plates, from the floor to the middle.
    fn station_line(&self, h: &Hull) -> Vec<Flat> {
        let half = self.half[0];
        let (foot, wall) = (half - h.reach, half + h.recess);
        let mut line = vec![[foot, -0.012], [foot, h.toe], [wall, h.foot]];
        match self.roof {
            "open" => line.push([wall, self.top]),
            "pitched" => {
                // Below the rafters and purlins.
                let level = |x: f64| self.station_pitch(x, 3.8);
                line.extend([[wall, level(wall)], [0., level(0.)]]);
            }
            "vault" => {
                line.push([wall, h.neck]);
                let n = self.station_steps() / 2;
                line.extend((0..=n).map(|i| {
                    let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64 / n as f64);
                    let x = if i == n { 0. } else { half * c };
                    [x, self.top + self.rise * s]
                }));
            }
            _ => line.extend([[wall, h.neck], [half - h.lean, h.ceiling], [0., h.ceiling]]),
        }
        line
    }
    /// The height below a pitched roof, `k` halves of a rafter under its skin.
    fn station_pitch(&self, x: f64, k: f64) -> f64 {
        let slope = (self.ceiling - self.top) / (self.half[0] + self.thick);
        self.ceiling - slope * x - k * (0.011 * self.size[0]).clamp(0.05, 0.22)
    }
    /// Flat pieces of a vault, more of them where they would get very wide.
    fn station_steps(&self) -> usize {
        self.q.pick(8, 14, 20) * if self.half[0] > 25. { 2 } else { 1 }
    }
    /// Bulkhead rings between the bays and at both ends, with light inside.
    fn station_rings(&mut self, h: &Hull) {
        let line = self.station_line(h);
        let last = line.len() - 1;
        // A section of distances into the room and along the depth.
        let ring = |mat: &str, section: &[Flat]| {
            let path = |[d, y]: &Flat| {
                let mut path = shift(&line, -d, false);
                let [a, b] = [line[last - 1], line[last]];
                if b[0] == 0. {
                    // Both halves meet in the middle.
                    let slope = (b[1] - a[1]) / (b[0] - a[0]);
                    path[last] = [0., b[1] - d * (1. + slope * slope).sqrt()];
                }
                (path, *y)
            };
            let paths: Vec<_> = section.iter().map(path).collect();
            let half = |side: f64| {
                let ring = |i: usize| {
                    let line = paths.iter();
                    line.map(|(p, y)| [side * p[i][0], *y, p[i][1]]).collect()
                };
                loft(mat, &(0..=last).map(ring).collect::<Vec<_>>())
            };
            half(-1.) + &half(1.)
        };
        let (w, p) = (h.rib, h.proud);
        let (slot, deep) = (0.3 * w, 0.7 * p);
        let (a, b) = (1.7 * w, 1.7 * w - 0.3 * p);
        let mut s = ring(
            &h.panel,
            &[[-0.05, -a], [0.3 * p, -b], [0.3 * p, b], [-0.05, a]],
        );
        for k in [-1., 1.] {
            let section = [
                [-0.05, w],
                [0.75 * p, w],
                [p, w - 0.25 * p],
                [p, slot],
                [deep, 0.7 * slot],
            ];
            s += &ring(&h.frame, &section.map(|[d, y]| [d, k * y]));
        }
        for (mat, y, d) in [(&h.soft, 0.75 * slot, 0.74), (&h.light, 0.26 * slot, 0.85)] {
            s += &ring(mat, &[[deep - 0.01, 0.], [d * p, -y], [d * p, y]]);
        }
        if h.fine {
            // Clips divide the light and give it a scale.
            let x = [0.2 * p, 0.96 * p].map(|d| line[2][0] - d);
            for k in [0.12, 0.38, 0.62, 0.88] {
                let z = h.foot + k * (h.neck - h.foot);
                let z = [z - 0.4 * slot, z + 0.4 * slot];
                for side in [-1., 1.] {
                    let [back, front] = x.map(|x| side * x);
                    let line = [[back, 0.5 * (z[0] + z[1])], [front, z[0]], [front, z[1]]];
                    s += &plate(&h.frame, &line, [-slot, slot]);
                }
            }
        }
        self.model("Ring", false, &s);
        let y = -self.half[1];
        self.text += &self.site.row("Ring", self.bays + 1, 0., y, self.bay, 0.);
    }

    /// The ends: an entrance, and a control wall around a hatch in colour.
    fn station_ends(&mut self, h: &Hull) {
        let (t, l) = (self.thick, self.end_length());
        // The back of the last ring needs a cover above a vault.
        let vault = self.roof == "vault";
        let high = self.ends_top() + if vault { 0.1 } else { 0. };
        let gates = self.gates();
        let n = self.q.pick(3, 6, 10);
        for (part, open) in [("Door", true), ("End", false)] {
            if !gates.contains(&open) {
                continue;
            }
            let port = if open {
                Port::new(self.door(0.24, 1.4, 6., 1.15), self.arch, true, n)
            } else {
                // Nobody passes a sealed hatch, so its head may start lower.
                let arch = std::mem::replace(&mut self.arch, "flat");
                let hole = self.door(0.44, 1.5, 16., 0.9);
                self.arch = arch;
                let mut port = Port::new(hole, "flat", true, n);
                // A nearly half round head closes fully, without a short edge.
                let r = port.half.min(0.55 * port.top);
                let x = if r > 0.8 * port.half { port.half } else { r };
                match arch {
                    "round" => (port.up, port.arc) = ([x, r], true),
                    "pointed" => port.up = [0.5 * port.half, 0.42 * port.top],
                    _ => {}
                }
                port
            };
            let body = if open {
                port.wall(&h.frame, l, high, [0.05, t])
            } else {
                block(&h.frame, [0., 0.05, 0.], [l, t, high])
            };
            self.model(part, true, &body);
            for (face, near) in [("Gate", true), ("Back", false)] {
                if gates[usize::from(!near)] != open {
                    continue;
                }
                self.end(part, near);
                // Without a door both ends are the same.
                if near && !open {
                    self.end("Back", true);
                    continue;
                }
                let mut desks = String::new();
                let mut body = self.station_gate(port, open, !near, &mut desks, h);
                if vault {
                    body += &self.station_spandrels(high - 0.01, h);
                }
                self.model(face, false, &body);
                self.end(face, near);
                if self.model("Desk", true, &desks) {
                    self.end("Desk", near);
                    if gates == [false; 2] {
                        self.end("Desk", true);
                    }
                }
            }
        }
    }
    /// Dark covers above a vault, where the plates would show outside.
    fn station_spandrels(&self, high: f64, h: &Hull) -> String {
        let (l, n) = (self.end_length(), self.station_steps() / 2);
        let k = 0.35 * self.thick.min(0.6);
        let mut line: Vec<_> = (0..=n)
            .map(|i| {
                let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_2 * i as f64 / n as f64);
                [(self.half[0] + k) * c, self.top + (self.rise + k) * s]
            })
            .collect();
        line.insert(0, [0.5 * l - 0.01, self.top]);
        let half = |side: f64| {
            let ring = |[x, z]: &Flat| {
                let (x, up) = (0.5 * l + side * x, high.max(z + 0.02));
                let line = [[-0.12, *z], [0.06, *z], [0.06, up], [-0.12, up]];
                line.map(|[y, z]| [x, y, z]).to_vec()
            };
            loft(&h.frame, &line.iter().map(ring).collect::<Vec<_>>())
        };
        half(-1.) + &half(1.)
    }
    /// The frame of a gate: its width, how far it stands out, its back.
    fn station_portal(&self, line: &[Flat], [rim, out, back]: [f64; 3], h: &Hull) -> String {
        let f = UPRIGHT;
        // Two frames with a channel of light between them.
        let base = 0.7 * out;
        let mut s = String::new();
        for (a, b, c, d) in [
            (-0.02, 0.3 * out - 0.02, 0.42 * rim, 0.46 * rim),
            (rim, rim - 0.3 * out, 0.66 * rim, 0.62 * rim),
        ] {
            let section = [
                [a, back],
                [a, base],
                [b, out],
                [c, out],
                [d, base],
                [d, back],
            ];
            s += &f.mould(&h.frame, line, &section, false);
        }
        for (mat, k, d) in [
            (&h.soft, [0.45, 0.63], 0.76),
            (&h.light, [0.51, 0.57], 0.86),
        ] {
            let section = bar(k.map(|k| k * rim), [base - 0.01, d * out]);
            s += &f.mould(mat, line, &section, false);
        }
        s
    }
    fn station_gate(
        &mut self,
        p: Port,
        open: bool,
        goal: bool,
        desks: &mut String,
        h: &Hull,
    ) -> String {
        let f = UPRIGHT;
        // The plates end below the edge of the last ring, clear of its light.
        let under = 0.95 * h.proud;
        let flat = matches!(self.roof, "flat" | "beams");
        let high = h.ceiling.min(self.ends_top()) - if flat { under } else { 0. };
        let line = Port { low: -0.01, ..p }.line();
        let rim = (0.2 * p.half)
            .clamp(0.1, 0.9)
            .min(0.6 * (h.ceiling - p.top).max(0.12));
        let out = (0.35 * rim).clamp(0.06, 0.3);
        let back = if open { -self.thick - 0.03 } else { -0.06 };
        let mut s = self.station_portal(&line, [rim, out, back], h);
        // Open leaves need a place beside the frame.
        let side = self.thick - h.recess + under;
        let room = p.mid - p.half - self.thick + h.recess - 3. * h.rib;
        let slide = if open { room.min(0.85 * p.half) } else { 0. };
        if !(open && self.hinged) {
            s += &self.station_leaves(p, &line, [rim, out, slide], goal, h);
        }
        let u = [p.mid - p.half - rim, p.mid + p.half + rim];
        // Larger plates around a control wall, which has enough small parts.
        let k = if goal { 1.3 } else { 1. };
        let side_by = (0.16 * k * self.size[0]).max(0.6);
        let size = [side_by, (0.24 * k * high).clamp(0.6, 3. * k * side_by)];
        // Beside the hatch a plain field: behind a desk, or for open leaves.
        let (inner, outer) = (p.half + rim, p.mid - side);
        let near = p.half + slide.max(rim) + if open { 0.1 } else { 0. };
        let edge = h.reach + h.proud + 0.08;
        let wide = (outer - near - edge - 0.08).min((0.34 * high).clamp(2.4, 6.));
        let desk = goal && h.fine && wide > 0.75;
        let tall = (0.56 * wide).min(0.6 * (high - 1.2));
        let (mut end, top) = if desk {
            (near + wide + 0.16, (1.4 + tall).min(high))
        } else if open {
            (near, p.top + 0.5 * rim)
        } else {
            (inner, h.toe)
        };
        if end > inner && outer - end < edge + 1.2 {
            end = outer;
        }
        for k in [-1., 1.] {
            let span = |a: f64, b: f64| {
                let [a, b] = [a, b].map(|x| p.mid + k * x);
                [a.min(b), a.max(b)]
            };
            if end > inner {
                let zone = tile(span(inner, end), [h.toe, top], [0.; 4]);
                let zone = shift(&zone, -0.5 * h.joint, true);
                s += &f.plate(&h.shade, &zone, [-0.05, 0.], h.bevel);
                s += &self.station_tiles(&f, span(inner, end), [top, high], size, h);
            }
            if desk {
                let u = span(near + 0.08, near + 0.08 + wide);
                *desks += &self.station_desk(u, h);
                s += &self.station_keys(u, h);
                s += &self.station_screen(&f, u, [1.2, 1.2 + tall], k > 0., h);
            }
            s += &self.station_tiles(&f, span(end, outer), [h.toe, high], size, h);
        }
        let mut low = p.top + rim;
        if goal && h.fine && high - low > 1. {
            let tall = (0.62 * (high - low)).min(0.44 * p.half);
            let v = [low + 0.12 * tall, low + 1.12 * tall];
            s += &self.station_screen(&f, [p.mid - 0.8 * p.half, p.mid + 0.8 * p.half], v, true, h);
            let zone = tile(u, [low, low + 1.24 * tall], [0.; 4]);
            s += &f.plate(
                &h.shade,
                &shift(&zone, -0.5 * h.joint, true),
                [-0.05, 0.],
                h.bevel,
            );
            low += 1.24 * tall;
        }
        s += &self.station_tiles(&f, u, [low, high], size, h);
        if goal {
            // Marks on the floor lead to the hatch, between the gratings.
            let floor = Field {
                v: [0., 1., 0.],
                ..UPRIGHT
            };
            let width = self.size[0];
            let a = p.half.min(if width < 5. { 0.4 } else { 0.185 } * width);
            let deep = (0.9 * a).min(0.25 * self.size[1]);
            let w = 0.07 * deep;
            for i in 0..3 {
                let y = -(0.2 + 0.3 * i as f64) * deep;
                let line = [[-a, y - 0.3 * deep], [0., y], [a, y - 0.3 * deep]];
                let line = line.map(|[x, y]| [p.mid + x, y]);
                s += &floor.mould(&h.accent, &line, &bar([-w, w], [-0.02, 0.006]), false);
            }
        }
        s + &self.station_corners(&f, p, u, [0., p.top + rim], h)
    }
    /// Sliding leaves: parked behind the frame, or closed below a lock.
    fn station_leaves(
        &self,
        p: Port,
        line: &[Flat],
        [rim, out, slide]: [f64; 3],
        goal: bool,
        h: &Hull,
    ) -> String {
        let mut s = String::new();
        let open = slide != 0.;
        let (edge, d) = if open {
            (p.half + 0.5 * rim, 0.4 * out)
        } else {
            (0.006, 0.2 * out)
        };
        let wide = p.half + slide - edge;
        if wide < 0.6 * rim {
            return s;
        }
        let right = line.iter().filter(|q| q[0] > p.mid - 1e-9);
        let mut leaf: Vec<_> = right.map(|q| [q[0] - p.mid + slide, q[1]]).collect();
        leaf.push([slide, line[0][1]]);
        let e = (0.07 * p.half).min(0.05 * p.top);
        // Without bevels the border alone needs edges of some length.
        let least = if h.fine { 5. * h.bevel } else { 2. * e };
        let leaf = cut(&leaf, [0, 1], edge, least);
        let inner = shift(&leaf, -e, true);
        let foot = p.top - p.up[1];
        let (low, high, g) = (0.24 * foot, 0.62 * foot, 0.8 * h.joint);
        let upper = cut(&inner, [1, 1], low + g, least);
        let (main, mark) = if goal {
            (&h.accent, &h.panel)
        } else {
            (&h.panel, &h.accent)
        };
        let bands = [
            (&h.shade, cut(&inner, [1, -1], low - g, least)),
            (main, cut(&upper, [1, -1], high - g, least)),
            (main, cut(&upper, [1, 1], high + g, least)),
        ];
        let face = d + 0.2 * out;
        for side in [-1., 1.] {
            let put = |line: &[Flat]| {
                let line = line.iter().map(|q| [p.mid + side * q[0], q[1]]);
                if side < 0. {
                    line.rev().collect()
                } else {
                    line.collect::<Vec<_>>()
                }
            };
            s += &UPRIGHT.plate(&h.frame, &put(&leaf), [-0.06, d], h.bevel);
            for (mat, band) in bands.iter().filter(|b| b.1.len() > 2) {
                s += &UPRIGHT.plate(mat, &put(band), [d - 0.02, face], 1.5 * h.bevel);
            }
            if !h.fine {
                continue;
            }
            // Slanted marks beside the seam.
            let w = 0.05 * p.half;
            let (a, b) = (0.42 * low, 0.8 * low);
            for i in 0..3 {
                let x = edge + 2. * e + 2.6 * w * i as f64;
                if x + w + b - a < edge + wide - 2. * e {
                    let line = [[x, a], [x + w, a], [x + w + b - a, b], [x + b - a, b]];
                    s += &UPRIGHT.plate(mark, &put(&line), [d, face + 0.006], 0.);
                }
            }
            let v = [high + 0.1 * foot, foot - 0.02 * p.top];
            if !open && v[1] - v[0] > 0.2 {
                let u = [e + 0.16 * p.half, 0.72 * p.half].map(|x| p.mid + side * x);
                let u = [u[0].min(u[1]), u[0].max(u[1])];
                s += &self.station_slots(&UPRIGHT.raised(face), u, v, h);
            }
        }
        if !open {
            let z = 0.5 * (low + high);
            for (mat, r, d) in [
                (&h.frame, 0.24, 0.55),
                (mark, 0.19, 0.62),
                (&h.frame, 0.165, 0.7),
                (&h.light, 0.05, 0.74),
            ] {
                let r = r * p.half;
                let line = tile([p.mid - r, p.mid + r], [z - r, z + r], [0.55 * r; 4]);
                s += &UPRIGHT.plate(mat, &line, [0., d * out], h.bevel);
            }
        }
        s
    }
    /// How far a desk reaches into the room.
    fn station_deep(&self) -> f64 {
        0.48_f64.min(0.05 * self.size[0])
    }
    /// The solid body of a desk at the height of people.
    fn station_desk(&self, u: Flat, h: &Hull) -> String {
        let (f, deep) = (UPRIGHT, self.station_deep());
        let k = deep / 0.48;
        let foot = [[0., -0.01], [0., 0.2 * k], [0.72, 0.2 * k], [0.72, -0.01]];
        let body = [
            [0.7, -0.01],
            [0.7, 0.3 * k],
            [0.8, deep],
            [0.86, deep],
            [1.08, 0.06 * k],
            [1.08, -0.01],
        ];
        let e = 0.08 * (u[1] - u[0]);
        f.rail(&h.frame, [u[0] + e, u[1] - e], &foot) + &f.rail(&h.panel, u, &body)
    }
    /// A stripe on the front of a desk and keys on its slope.
    fn station_keys(&mut self, u: Flat, h: &Hull) -> String {
        let deep = self.station_deep();
        let k = deep / 0.48;
        let mut s = UPRIGHT.raised(deep).strip(
            &h.accent,
            [u[0] + 0.02, u[1] - 0.02],
            [0.815, 0.845],
            [-0.01, 0.008],
        );
        let (top, l) = Field::slope([-deep, 0.86], [-0.06 * k, 1.08]);
        let line = [u[0] + 0.05, u[1] - 0.05];
        s += &top.strip(&h.frame, line, [0.12 * l, 0.88 * l], [-0.01, 0.006]);
        let size = [((line[1] - line[0]) / 6.).max(0.1), 0.38 * l];
        for (_, u, v) in cells(
            [line[0] + 0.02, line[1] - 0.02],
            [0.17 * l, 0.83 * l],
            size,
            0.014,
        ) {
            let kind = self.rng.unit();
            let mat = match (8. * kind) as usize {
                0 => &h.accent,
                1 => &h.light,
                2 | 3 => &h.screen,
                _ => &h.shade,
            };
            s += &top.strip(mat, u, v, [0., 0.018]);
        }
        s
    }
    /// A lit screen with a dial and bars, or with a curve.
    fn station_screen(&mut self, f: &Field, u: Flat, v: Flat, curve: bool, h: &Hull) -> String {
        let (w, tall) = (u[1] - u[0], v[1] - v[0]);
        let rim = 0.05 * tall;
        let line = shift(&tile(u, v, [0.12 * tall; 4]), -rim, true);
        let mut s = f.plate(&h.screen, &line, [-0.01, 0.03], 0.);
        s += &f.mould(
            &h.frame,
            &line,
            &bar([-0.004, rim], [-0.01, 0.03 + 0.6 * rim]),
            true,
        );
        let f = f.raised(0.03);
        let at = |x: f64, z: f64| [u[0] + x * w, v[0] + z * tall];
        let thin = (0.012 * tall).max(0.006);
        let d = [-0.01, 0.008];
        // Faint lines behind the signs.
        for z in [0.26, 0.5, 0.74] {
            let z = at(0., z)[1];
            s += &f.inlay(
                &h.soft,
                [at(0.07, 0.)[0], at(0.93, 0.)[0]],
                [z - 0.3 * thin, z + 0.3 * thin],
                [-0.02, 0.004],
            );
        }
        let start = if curve {
            let mut z = 0.4;
            let points: Vec<_> = (0..=8)
                .map(|i| {
                    z = (z + 0.5 * (self.rng.unit() - 0.45)).clamp(0.2, 0.8);
                    at(0.08 + 0.065 * i as f64, z)
                })
                .collect();
            s += &f.mould(&h.light, &points, &bar([-thin, thin], d), false);
            0.7
        } else {
            let r = 0.32 * tall;
            let [x, z] = at(0.08, 0.5);
            let dial = |r: f64| {
                tile(
                    [x + 0.32 * tall - r, x + 0.32 * tall + r],
                    [z - r, z + r],
                    [0.58 * r; 4],
                )
            };
            s += &f.mould(&h.light, &dial(r), &bar([-2. * thin, 0.], d), true);
            s += &f.mould(&h.accent, &dial(0.62 * r), &bar([-3. * thin, 0.], d), true);
            s += &f.plate(&h.light, &dial(0.2 * r), d, 0.);
            0.08 + 0.72 * tall / w
        };
        let n = 6;
        let step = (0.92 - start) / n as f64;
        for i in 0..n {
            let z = 0.24 + 0.52 * self.rng.unit();
            let mat = if i == 3 { &h.accent } else { &h.light };
            let [a, low] = at(start + i as f64 * step, 0.18);
            let [b, top] = at(start + (i as f64 + 0.55) * step, z);
            s += &f.inlay(mat, [a, b], [low, top], [-0.025, d[1]]);
        }
        s
    }

    /// Plates between dark sills below the rings, with two strips of grating.
    fn station_floor(&mut self, h: &Hull) {
        if !h.fine {
            return;
        }
        let ([width, bay], half) = ([self.size[0], self.bay], self.half[0]);
        let floor = self.mat("Floor");
        let f = Field {
            v: [0., 1., 0.],
            ..UPRIGHT
        };
        let y = [1.3 * h.rib, bay - 1.3 * h.rib];
        let mut s = f.inlay(&h.frame, [-half, half], [0., y[0]], [-0.05, 0.]);
        s += &f.inlay(&h.frame, [-half, half], [y[1], bay], [-0.05, 0.]);
        let wide = (0.035 * width).clamp(0.25, 1.4);
        let x = [0.2 * width, 0.2 * width + wide];
        let grate = width >= 5.;
        let zones = if grate {
            vec![[-half, -x[1]], [-x[0], x[0]], [x[1], half]]
        } else {
            vec![[-half, half]]
        };
        let size = (width / 9.).clamp(0.8, 5.);
        for zone in zones {
            for (_, u, v) in cells(zone, y, [size; 2], 0.35 * h.joint) {
                let line = tile(u, v, [0.8 * h.joint; 4]);
                s += &f.cover(&floor, &line, [-0.5 * h.bevel, 0.], 0.5 * h.bevel);
            }
        }
        if grate {
            let n = ((y[1] - y[0]) / 0.1).round().clamp(6., 60.);
            let step = (y[1] - y[0]) / n;
            for side in [-1., 1.] {
                // Bars whose lower side ends as an edge in the floor.
                let mid = side * 0.5 * (x[0] + x[1]);
                let u = [mid - 0.5 * wide + 0.02, mid + 0.5 * wide - 0.02];
                let v = [y[0] + 0.325 * step, y[0] + 0.675 * step];
                let bar = f.inlay(&h.shade, u, v, [-0.08, -0.002]);
                s += &bar.replace('\n', &format!(" repeat={n} by={}\n", show([0., step, 0.])));
                for x in x.map(|x| side * x) {
                    let u = [x - 0.02, x + 0.02];
                    s += &f
                        .turned()
                        .inlay(&h.accent, [0., bay], [-u[1], -u[0]], [-0.05, 0.004]);
                }
            }
        }
        self.model("Floor", false, &s);
        self.bays("Floor", 0., 0.);
    }

    /// A long luminaire: tubes before a pale back, behind blades.
    fn station_tubes(&self, f: &Field, u: Flat, v: Flat, h: &Hull) -> String {
        let w = v[1] - v[0];
        let e = 0.05 * w;
        // The outer blades cover the ends of the rest.
        let u = [u[0] + e, u[1] - e];
        let mut s = f.inlay(&h.soft, u, v, [-0.055, -0.045]);
        let n = (w / 0.4).round().clamp(2., 5.);
        for i in 0..n as usize {
            let v = [-0.09, 0.09].map(|k| v[0] + (i as f64 + 0.5 + k) * w / n);
            s += &f.inlay(&h.light, u, v, [-0.09, -0.02]);
        }
        let most = self.q.pick(2., 9., 14.);
        let n = ((u[1] - u[0]) / (0.8 * w)).round().clamp(2., most);
        for i in 0..=n as usize {
            let a = u[0] + (u[1] - u[0]) * i as f64 / n;
            // Blades that taper above the light.
            let across = [-a - e, e - a];
            s += &f.turned().inlay(&h.frame, v, across, [-0.12, 0.02]);
        }
        for a in v {
            s += &f.strip(&h.shade, u, [a - e, a + e], [-0.065, 0.03]);
        }
        s
    }
    /// Plates between the rings, or services in the open above them.
    fn station_ceiling(&mut self, h: &Hull) {
        let bay = self.bay;
        let f = Field {
            o: [0., 0., h.ceiling],
            u: [0., 1., 0.],
            v: [1., 0., 0.],
        };
        let half = self.half[0] - h.lean;
        let (all, y) = ([0., bay], [h.rib, bay - h.rib]);
        let cove = (0.02 * half).clamp(0.04, 0.2);
        let spine = 0.14 * half;
        let open = self.roof == "beams";
        let deep = self.top - h.ceiling;
        let rows = if open { [0.12, 0.24] } else { [0.3, 0.46] }.map(|k| k * half);
        let sides = self.q.pick(8, 14, 20);
        let mut s = String::new();
        if self.place.covered {
            return self.station_storey(&f, half, h);
        }
        for side in [-1., 1.] {
            let span = |a: f64, b: f64| if side > 0. { [a, b] } else { [-b, -a] };
            let u = span(half - 0.8 * cove, half - 0.3 * cove);
            s += &f.inlay(&h.light, y, u, [-0.05, -0.01]);
            // Between the shoulders of the rings.
            let lamp = [1.75 * h.rib, bay - 1.75 * h.rib];
            s += &self.station_tubes(&f, lamp, span(rows[0], rows[1]), h);
            if !open {
                for u in [span(spine, rows[0]), span(rows[1], half - cove)] {
                    let size = [0.5 * (y[1] - y[0]), 0.3 * half];
                    s += &self.station_tiles(&f, y, u, size, h);
                }
                continue;
            }
            // The housing of the lamps, a duct, pipes and a tray.
            for (u, d) in [
                (span(rows[0], rows[1]), [-0.4 * deep, -0.04]),
                (
                    span(0.78 * half, 0.92 * half),
                    [-0.4 * deep, -0.16 * deep - 0.03],
                ),
                (span(half - cove, half), [-deep - 0.01, -0.04]),
            ] {
                s += &f.strip(&h.frame, all, u, d);
            }
            let tray = f.raised(-0.16 * deep);
            let u = span(0.78 * half, 0.92 * half);
            s += &self.station_tiles(&tray, y, u, [0.34 * bay, half], h);
            let mut tube = |mat: &str, x: f64, z: f64, r: f64, y: Flat| {
                let line = y.map(|y| f.at([y, side * x * half], -z * deep));
                s += &pipe(mat, &line, r * deep, sides);
            };
            tube(&h.metal, 0.47, 0.55, 0.32, all);
            let n = self.q.pick(1, 3, 4);
            for i in 0..n {
                let y = (i as f64 + 0.5) * bay / n as f64;
                tube(
                    &h.metal,
                    0.47,
                    0.55,
                    0.35,
                    [y - 0.02 * deep, y + 0.02 * deep],
                );
            }
            tube(&h.accent, 0.6, 0.3, 0.09, all);
            tube(&h.shade, 0.645, 0.3, 0.13, all);
            tube(&h.metal, 0.69, 0.3, 0.07, all);
        }
        if open {
            // Girders over the rings carry everything.
            let (w, m) = (0.8 * h.rib, 0.5 * bay);
            let x = [-self.half[0], self.half[0]];
            for (y, low) in [
                ([0., w], 0.),
                ([bay - w, bay], 0.),
                ([m - 0.4 * w, m + 0.4 * w], 0.7),
            ] {
                s += &f.strip(&h.frame, y, x, [-deep - 0.01, -low * deep]);
            }
        } else {
            // A housing with slots runs along the middle.
            let low = 0.6 * h.proud;
            let half = [[1., -0.05], [1., 0.3 * low], [0.8, low]];
            let mut line = half.map(|[x, d]| [x * spine, d]).to_vec();
            line.extend(half.iter().rev().map(|[x, d]| [-x * spine, *d]));
            s += &f.rail(&h.shade, all, &line);
            let f = f.raised(low);
            for u in [[y[0], 0.46 * bay], [0.54 * bay, y[1]]] {
                let u = [u[0] + 0.05 * bay, u[1] - 0.05 * bay];
                s += &self.station_slots(&f, u, [-0.6 * spine, 0.6 * spine], h);
            }
        }
        self.model("Ceiling", false, &s);
        self.bays("Ceiling", 0., 0.);
    }

    /// Plates below the next storey, in strips. Only those above stairs are
    /// left out.
    fn station_storey(&mut self, f: &Field, half: f64, h: &Hull) {
        let bay = self.bay;
        let y = [h.rib, bay - h.rib];
        let (w, n) = (0.5 * half, 0.07 * half);
        let mut s = String::new();
        for x in [[-0.5 * w, 0.5 * w - 2. * n], [0.5 * w - 2. * n, 0.5 * w]] {
            s += &self.station_tiles(f, y, x, [0.5 * bay, w], h);
        }
        self.model("Ceiling", false, &s);
        let y = [1.75 * h.rib, bay - 1.75 * h.rib];
        let lamp = self.station_tubes(&f.raised(0.06), y, [-n, n], h);
        self.model("Tubes", false, &lamp);
        for x in [-1.5 * w, -0.5 * w] {
            self.bays("Ceiling", x, 0.);
            let y = self.half[1];
            self.text += &self.site.row("Ceiling", self.bays, -x, y, -bay, 180.);
        }
        for x in [-0.86 * w, 0.86 * w] {
            self.bays("Tubes", x, 0.);
        }
    }

    /// Curved plates between the rings, with two lines of light.
    fn station_vault(&mut self, h: &Hull) {
        let n = self.station_steps();
        let t = self.thick.min(0.6);
        let (mut shell, mut s) = (String::new(), String::new());
        for i in 0..n {
            let at = |i: usize, k: f64| {
                let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
                [-(self.half[0] + k) * b, self.top + (self.rise + k) * a]
            };
            let ring = [at(i, 0.062), at(i, t), at(i + 1, t), at(i + 1, 0.062)];
            shell += &plate(&h.frame, &ring, [0., self.bay]);
            let ([a, c], [b, d]) = (at(i, 0.), at(i + 1, 0.));
            let l = distance([a, c], [b, d]);
            let f = Field {
                o: [a, 0., c],
                u: [0., 1., 0.],
                v: [(b - a) / l, 0., (d - c) / l],
            };
            let u = [h.rib, self.bay - h.rib];
            let step = i.min(n - 1 - i);
            if step + 1 == n / 2 {
                // The crown carries slots.
                s += &self.station_tiles(&f, u, [0., l], [0.5 * self.bay, l], h);
                continue;
            }
            let mut v = [0., l];
            if step == n / 4 {
                let g = 0.15 * l;
                let (dark, rest) = if i < n / 2 {
                    ([l - g, l], [0., l - g])
                } else {
                    ([0., g], [g, l])
                };
                v = rest;
                s += &f.inlay(&h.soft, u, dark, [-0.06, -0.045]);
                let lit = [dark[0] + 0.27 * g, dark[1] - 0.27 * g];
                s += &f.inlay(&h.light, u, lit, [-0.06, -0.03]);
            }
            let mat = if step == 0 { &h.shade } else { &h.panel };
            for (_, u, v) in cells(u, v, [0.5 * self.bay, l], 0.5 * h.joint) {
                let line = tile(u, v, [0.; 4]);
                s += &if h.fine {
                    f.cover(mat, &line, [-0.07, 0.], h.bevel)
                } else {
                    f.plate(mat, &line, [-0.07, 0.], 0.)
                };
            }
        }
        self.model("Roof", true, &shell);
        self.bays("Roof", 0., 0.);
        self.model("Ceiling", false, &s);
        self.bays("Ceiling", 0., 0.);
    }

    /// Shafts with cut corners below a box girder, with a collar of light.
    fn station_columns(&mut self, h: &Hull) {
        let [bay, width] = [self.bay, self.size[0]];
        let crown = self.crown(0.);
        let r = (0.05 * crown)
            .min(0.12 * bay)
            .clamp(0.12, 0.02 * width.max(8.) + 0.12);
        let a = 1.15 * r;
        // The girder carries the roof, which may be lower beside the wall.
        let under = |x: f64| match self.roof {
            "flat" | "beams" => h.ceiling,
            "pitched" => self.station_pitch(self.aisle - x, 2.2),
            _ => self.crown(x),
        };
        let top = [a, -a].map(|x| under(x) + 0.02);
        let low = if self.roof == "pitched" {
            under(-a)
        } else {
            self.crown(-a)
        };
        let up = low - (1.5 * r).min(0.12 * crown);
        // Rings of a square with cut corners: half its width, then the height.
        let stack = |mat: &str, line: &[Flat]| {
            let ring = |[a, z]: &Flat| {
                let line = tile([-a * r, a * r], [-a * r, a * r], [0.55 * a * r; 4]);
                line.into_iter().map(|[x, y]| [x, y, z * r]).collect()
            };
            loft(mat, &line.iter().map(ring).collect::<Vec<_>>())
        };
        let end = up / r;
        let head = end - 1.6;
        let foot = [[1.5, 0.], [1.5, 0.3], [1.1, 1.], [1.1, 1.1]];
        let shaft = [[1., 1.08], [1., head - 0.3], [0.9, head - 0.2]];
        let capital = [[0.95, 0.1], [1.1, 0.3], [1.7, 1.35], [1.7, 1.62]];
        let mut s = stack(&h.frame, &foot) + &stack(&h.panel, &shaft);
        s += &stack(&h.light, &[[0.82, head - 0.25], [0.82, head + 0.12]]);
        s += &stack(&h.frame, &capital.map(|[a, z]| [a, head + z]));
        self.model("Column", true, &s);
        if h.fine {
            let band = 1. + 0.006 / r;
            let mut s = stack(&h.accent, &[[band, 1.3], [band, 1.42]]);
            let (low, high) = (1.7, head - 0.75);
            for k in [1. / 3., 2. / 3.] {
                let z = low + (high - low) * k;
                s += &stack(&h.frame, &[[band, z - 0.04], [band, z + 0.04]]);
            }
            // A dark strip with a line of light on each side.
            for [x, y] in [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]] {
                let f = Field {
                    o: [x * r, y * r, 0.],
                    u: [-y, x, 0.],
                    ..UPRIGHT
                };
                let v = [low * r, high * r];
                let line = tile([-0.2 * r, 0.2 * r], v, [0.12 * r; 4]);
                s += &f.plate(&h.frame, &line, [-0.02, 0.05 * r], 0.02 * r);
                let v = [v[0] + 0.1 * r, v[1] - 0.1 * r];
                let u = [-0.045 * r, 0.045 * r];
                s += &f.strip(&h.light, u, v, [0., 0.05 * r + 0.004]);
            }
            self.model("Shaft", false, &s);
        }
        let line = [
            [-0.7 * a, up],
            [0.7 * a, up],
            [a, up + 0.3 * a],
            [a, top[1]],
            [-a, top[0]],
            [-a, up + 0.3 * a],
        ];
        self.model("Beam", true, &plate(&h.shade, &line, [0., bay]));
        for x in [-self.aisle, self.aisle] {
            self.lines("Column", x, 0.);
            if h.fine {
                self.lines("Shaft", x, 0.);
            }
        }
        self.bays("Beam", self.aisle, 0.);
        let y = self.half[1];
        self.text += &self.site.row("Beam", self.bays, -self.aisle, y, -bay, 180.);
    }

    /// An eight-sided ring of light on thin rods.
    fn station_lamp(&self, h: &Hull) -> String {
        let r = (0.05 * self.size[0])
            .min(0.11 * self.size[2])
            .clamp(0.18, 1.8);
        let at = [0., 0., self.lamp()];
        let body = [
            [0.84, 0.03],
            [0.98, 0.],
            [1.06, 0.08],
            [1.06, 0.2],
            [0.98, 0.26],
            [0.84, 0.22],
        ];
        let glow = bar([0.8, 0.86], [0.05, 0.19]);
        let mut s = lathe(&h.frame, at, &body.map(|p| p.map(|v| v * r)), 8);
        s += &lathe(&h.light, at, &glow.map(|p| p.map(|v| v * r)), 8);
        // Beside the middle axis, where the plan of a room is measured.
        for (a, b) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)] {
            let (k, q) = (0.65 * r, 0.2 * r);
            let low = [a * k, b * k, at[2] + 0.2 * r];
            let high = [a * q, b * q, self.ceiling + 0.02];
            s += &beam(&h.frame, low, high, 0.03 * r, 0.03 * r);
        }
        s
    }
}
