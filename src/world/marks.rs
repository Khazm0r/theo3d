//! Places for a game: where the player starts, enemies, camps, treasures,
//! points of interest, resting places and the ways of patrols. The script asks
//! for them with `marks` and `mark`, `check/marks` finds them in the finished
//! scene. The models of the scene never change.
use super::*;
use crate::canvas::{Canvas, PAPER};
use std::collections::HashMap;
use theo_render::{Camera, CameraSpec, Look, Pass};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Start,
    Camp,
    Enemy,
    Treasure,
    Point,
    Rest,
}
impl Kind {
    /// In the order in which they are looked for.
    pub const ALL: [Self; 6] = [
        Self::Start,
        Self::Camp,
        Self::Enemy,
        Self::Treasure,
        Self::Point,
        Self::Rest,
    ];
    pub fn name(self) -> &'static str {
        ["start", "camp", "enemy", "treasure", "point", "rest"][self as usize]
    }
    /// Several of them, also the option of `marks` that counts them.
    pub fn plural(self) -> &'static str {
        ["start", "camps", "enemies", "treasures", "points", "rests"][self as usize]
    }
    /// Its first letter in capitals, for names of nodes.
    pub fn title(self) -> &'static str {
        ["Start", "Camp", "Enemy", "Treasure", "Point", "Rest"][self as usize]
    }
}

/// One `marks` line.
#[derive(Clone, Default)]
pub(crate) struct Wish {
    pub line: usize,
    /// How many of each kind, in the order of `Kind::ALL`.
    pub counts: [usize; 6],
    pub routes: usize,
    pub seed: u32,
    /// Lower and upper corner.
    pub area: Option<[f64; 4]>,
    /// A room, building, space or site.
    pub within: Option<String>,
    /// Metres between the start and the first enemy.
    pub away: Option<f64>,
    /// Metres between two marks of one kind.
    pub apart: Option<f64>,
}
/// `mark Boss enemy 4,5`
#[derive(Clone)]
pub(crate) struct Single {
    pub line: usize,
    pub name: String,
    pub kind: Kind,
    pub at: Vec3,
    /// Whether the line gives a height.
    pub high: bool,
    pub yaw: Option<f64>,
    pub within: Option<String>,
}
/// `mark Watch route 0,0 8,0 8,6 closed=true`
#[derive(Clone)]
pub(crate) struct Beat {
    pub line: usize,
    pub name: String,
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
    pub within: Option<String>,
}
/// What the script asks for.
#[derive(Clone, Default)]
pub(crate) struct Order {
    pub wishes: Vec<Wish>,
    pub singles: Vec<Single>,
    pub beats: Vec<Beat>,
}
impl Order {
    pub fn is_empty(&self) -> bool {
        self.wishes.is_empty() && self.singles.is_empty() && self.beats.is_empty()
    }
}

#[derive(Clone)]
pub(crate) struct Mark {
    pub name: String,
    pub kind: Kind,
    /// Where the feet stand.
    pub at: Vec3,
    /// Like that of a model: 0 looks along -Y.
    pub yaw: f64,
    pub building: String,
    pub room: String,
    pub site: String,
    /// Way from the start as a share of the longest one.
    pub difficulty: f64,
    pub camp: Option<String>,
    pub route: Option<String>,
}
#[derive(Clone)]
pub(crate) struct Route {
    pub name: String,
    /// `camp`, `building`, `path`, `rooms`, `ground` or `own`.
    pub around: &'static str,
    /// A closed line does not repeat its first point.
    pub closed: bool,
    pub points: Vec<Vec3>,
    /// Half of the tangent at each point for a rounded curve.
    pub bends: Vec<Vec3>,
    /// Points where somebody stops, with seconds.
    pub waits: Vec<(usize, f64)>,
    pub enemy: Option<String>,
    pub difficulty: f64,
}
impl Route {
    pub fn length(&self) -> f64 {
        let last = self
            .closed
            .then(|| [self.points[self.points.len() - 1], self.points[0]]);
        let pairs = self.points.windows(2).map(|p| [p[0], p[1]]);
        pairs.chain(last).map(|[a, b]| a.distance(b)).sum()
    }
}
#[derive(Clone, Default)]
pub(crate) struct Marks {
    pub list: Vec<Mark>,
    pub routes: Vec<Route>,
}

impl Marks {
    /// For the receipt, with lengths in the unit of the script.
    pub fn report(&self, unit: f64) -> Value {
        let unit = if unit > 0. { unit } else { 1. };
        // Centimetres, whatever the unit.
        let show = |x: f64| (x * 100.).round() / (100. * unit).round() + 0.;
        let place = |p: Vec3| p.to_array().map(show);
        let list = self.list.iter().map(|m| {
            let mut v = json!({"name":m.name,"kind":m.kind.name(),"at":place(m.at),
                "yaw":m.yaw.round() + 0.,"difficulty":m.difficulty});
            let told = [
                ("building", &m.building),
                ("room", &m.room),
                ("site", &m.site),
            ];
            for (key, text) in told {
                if !text.is_empty() {
                    v[key] = json!(text);
                }
            }
            for (key, text) in [("camp", &m.camp), ("route", &m.route)] {
                if let Some(text) = text {
                    v[key] = json!(text);
                }
            }
            v
        });
        let list: Vec<_> = list.collect();
        let routes = self.routes.iter().map(|r| {
            let points: Vec<_> = r.points.iter().map(|p| place(*p)).collect();
            let mut v = json!({"name":r.name,"around":r.around,"closed":r.closed,
                "length":show(r.length()),"difficulty":r.difficulty,"points":points,"waits":r.waits});
            if let Some(enemy) = &r.enemy {
                v["enemy"] = json!(enemy);
            }
            v
        });
        let routes: Vec<_> = routes.collect();
        let name = if unit == 1. { "m" } else { "cm" };
        json!({"unit":name,"list":list,"routes":routes})
    }
}

const COLORS: [[u8; 3]; 6] = [
    [90, 235, 110],
    [255, 140, 30],
    [255, 62, 52],
    [255, 214, 50],
    [90, 200, 255],
    [215, 140, 255],
];
const WAY: [u8; 3] = [255, 120, 105];

/// The scene from above with everything that was found.
/// What a plan shows in another way than a picture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Heat {
    /// It would only hide the ground.
    Smoke,
    Lava,
    /// Cooled plates that drift on lava.
    Crust,
}
impl Heat {
    pub fn of(id: &str, look: &Look) -> Option<Self> {
        let ends = |end: &str| {
            let names = look.materials.iter().map(|m| m.name.as_deref());
            names.flatten().any(|n| n.ends_with(end))
        };
        // The bed of a stream carries its name too, but nothing glows there.
        let glows = look.materials.iter().any(|m| m.emission != [0.; 3]);
        match glows {
            true if ends("Smoke") => Some(Self::Smoke),
            true if ends("Lava") => Some(Self::Lava),
            // Clinker on the banks is of the same stuff.
            false if ends("Crust") && id.ends_with("Plates") => Some(Self::Crust),
            _ => None,
        }
    }
    /// Lava is out of reach and seen at once.
    fn color(self) -> [f64; 3] {
        match self {
            Self::Crust => [214., 74., 16.],
            _ => [255., 122., 24.],
        }
    }
}

pub(super) struct Sheet<'a> {
    pub marks: &'a Marks,
    pub rooms: &'a [Zone],
    pub library: &'a Library,
    pub groups: &'a [LayoutGroup],
    pub bounds: Bounds,
    pub look: &'a Look,
    /// By the number of a placement, for lava and its crust.
    pub heat: HashMap<u16, Heat>,
}
impl Sheet<'_> {
    /// What the picture shows, and floor and height of the first storey if
    /// rooms are a good part of it.
    fn frame(&self) -> ([Vec3; 2], Option<[f64; 2]>) {
        let routes = self.marks.routes.iter().flat_map(|r| &r.points);
        let all = self.marks.list.iter().map(|m| &m.at).chain(routes);
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in all {
            (lo, hi) = (lo.min(*p), hi.max(*p));
        }
        // A room belongs to it as a whole.
        let (low, high) = (lo - Vec3::splat(4.), hi + Vec3::splat(4.));
        let mut share = 0f64;
        let mut floor = f64::INFINITY;
        let mut tall = 0f64;
        for r in self.rooms {
            let [a, b, c, d] = r.area(0.);
            if a > high.x || c < low.x || b > high.y || d < low.y {
                continue;
            }
            lo = lo.min(Vec3::new(a, b, r.at.z));
            hi = hi.max(Vec3::new(c, d, r.at.z));
            // Cellars and upper floors hide nothing in the cut of the first one.
            if r.size.z > 0. && r.at.z > -1. && r.at.z < floor + 1. {
                // The lowest ceiling of this floor, a canyon has none.
                tall = if r.at.z < floor - 1. {
                    r.size.z
                } else {
                    tall.min(r.size.z)
                };
                floor = floor.min(r.at.z);
            }
        }
        if floor.is_infinite() {
            // Everything lies below the ground.
            let near = self.rooms.iter().filter(|r| r.size.z > 0.);
            let top = near.max_by(|a, b| a.at.z.total_cmp(&b.at.z));
            (floor, tall) = top.map_or((0., 0.), |r| (r.at.z, r.size.z));
        }
        // Of a dungeon the gate alone stands above the ground.
        for z in self
            .rooms
            .iter()
            .map(|r| r.at.z)
            .filter(|z| *z < floor + 1.)
        {
            let level = self.rooms.iter().filter(|r| (r.at.z - z).abs() < 1.);
            share = level.map(|r| r.size.x * r.size.y).sum::<f64>().max(share);
        }
        let size = hi - lo;
        let cut = share > 0.1 * size.x * size.y;
        ([lo, hi], cut.then_some([floor, tall]))
    }
    /// Floor and height of each storey that holds a mark, the first one first.
    fn storeys(&self, first: [f64; 2]) -> Vec<[f64; 2]> {
        let mut list = vec![first];
        let ways = self.marks.routes.iter().flat_map(|r| &r.points);
        for p in self.marks.list.iter().map(|m| &m.at).chain(ways) {
            let Some(r) = self.rooms.iter().find(|r| r.holds(*p, 0.)) else {
                continue;
            };
            if list.iter().all(|l| (l[0] - r.at.z).abs() > 1.5) {
                list.push([r.at.z, r.size.z]);
            }
        }
        // Down through the cellars, then up through the floors.
        let order = |z: f64| if z < first[0] { -1e6 - z } else { z };
        list[1..].sort_by(|a, b| order(a[0]).total_cmp(&order(b[0])));
        list
    }
    /// Which storey a place belongs to. The open land is on the first one.
    fn storey(&self, p: Vec3, list: &[[f64; 2]]) -> usize {
        let room = self.rooms.iter().find(|r| r.holds(p, 0.));
        let own = room.and_then(|r| list.iter().position(|l| (l[0] - r.at.z).abs() <= 1.5));
        own.unwrap_or(0)
    }

    /// One picture, or one of each storey. Returns the names of the files.
    pub fn write(&self, dir: &Path) -> Result<Vec<String>> {
        let (frame, cut) = self.frame();
        let Some(first) = cut else {
            self.draw(dir, "marks.png", frame, None)?;
            return Ok(vec!["marks.png".into()]);
        };
        let list = self.storeys(first);
        let names = (1..=list.len()).map(|i| match i {
            1 => "marks.png".into(),
            _ => format!("marks_{i}.png"),
        });
        let names: Vec<String> = names.collect();
        for (i, name) in names.iter().enumerate() {
            self.draw(dir, name, frame, Some((&list, i)))?;
        }
        Ok(names)
    }

    fn draw(
        &self,
        dir: &Path,
        name: &str,
        [lo, hi]: [Vec3; 2],
        storey: Option<(&[[f64; 2]], usize)>,
    ) -> Result<()> {
        let cut = storey.map(|(list, i)| {
            let [floor, tall] = list[i];
            floor + (0.75 * tall).min(2.2).max(0.45 * tall)
        });
        let here = |p: Vec3| storey.is_none_or(|(list, i)| self.storey(p, list) == i);
        let mid = (lo + hi) * 0.5;
        let more = 3f64.max(0.06 * (hi - lo).max_element());
        let extent = [hi.x - lo.x + 2. * more, hi.y - lo.y + 2. * more];
        let long = 1100. / extent[0].max(extent[1]);
        let size = extent.map(|e| ((e * long).round() as u32).clamp(420, 1100));
        let tall = extent[1].max(extent[0] * f64::from(size[1]) / f64::from(size[0]));
        let height = cut.unwrap_or(self.bounds.max.z + 1.);
        let eye = mid.with_z(height);
        let view = Look {
            size,
            pass: Pass::Albedo,
            samples: 1,
            denoise: false,
            caustics: None,
            bloom: None,
            camera: CameraSpec {
                eye: Some(eye.to_array()),
                target: Some((eye - Vec3::Z).to_array()),
                up: Some([0., 1., 0.]),
                height: Some(tall),
                ..Default::default()
            },
            ..self.look.clone()
        };
        let image = self.library.render(self.groups, self.bounds, &view)?;
        let probe = self.library.probe(self.groups, self.bounds)?;
        let mut canvas = Canvas {
            size,
            pixels: image.pixels().to_vec(),
        };
        let from = image.camera();
        shade(&mut canvas, &from, &probe, cut.is_some(), &self.heat);
        let [w, h] = size.map(f64::from);
        let place = |p: Vec3| {
            let ([u, v], _) = (from.project(p.with_z(height - 1.))).unwrap_or(([0.5; 2], 1.));
            [u * w, v * h]
        };
        for r in &self.marks.routes {
            let mut line: Vec<_> = r.points.iter().map(|p| (place(*p), here(*p))).collect();
            if r.closed {
                line.push(line[0]);
            }
            for (width, color) in [(5., PAPER), (2.4, WAY)] {
                for p in line.windows(2).filter(|p| p[0].1 || p[1].1) {
                    canvas.line(p[0].0, p[1].0, width, 0., color);
                }
            }
            for (i, _) in r.waits.iter().filter(|w| line[w.0].1) {
                canvas.dot(line[*i].0, 2.2, WAY);
            }
        }
        let mut order: Vec<_> = self.marks.list.iter().filter(|m| here(m.at)).collect();
        order.sort_by_key(|m| std::cmp::Reverse(m.kind as usize));
        for m in order {
            let color = COLORS[m.kind as usize];
            let p = place(m.at);
            let (s, c) = libm::sincos(m.yaw.to_radians());
            let radius = if m.kind == Kind::Start { 7. } else { 5. };
            // Where it looks. The picture has -Y at the bottom.
            let tip = [p[0] + s * 2.4 * radius, p[1] + c * 2.4 * radius];
            canvas.line(p, tip, 4., 0., PAPER);
            canvas.line(p, tip, 2., 0., color);
            canvas.dot(p, radius, color);
        }
        let floor = storey.filter(|s| s.0.len() > 1).map(|(list, i)| list[i][0]);
        self.legend(&mut canvas, h / tall, floor, &here);
        canvas.write(dir, name)
    }

    fn legend(
        &self,
        canvas: &mut Canvas,
        scale: f64,
        floor: Option<f64>,
        here: &dyn Fn(Vec3) -> bool,
    ) {
        let [w, h] = canvas.size.map(f64::from);
        let mut row = 14.;
        for kind in Kind::ALL {
            let n = self
                .marks
                .list
                .iter()
                .filter(|m| m.kind == kind && here(m.at))
                .count();
            if n > 0 {
                let text = format!("{n} {}", kind.plural().to_uppercase());
                canvas.text([0., row], &text, 2, COLORS[kind as usize]);
                row += 18.;
            }
        }
        let near = |r: &&Route| r.points.iter().any(|p| here(*p));
        let n = self.marks.routes.iter().filter(near).count();
        if n > 0 {
            canvas.text([0., row], &format!("{n} ROUTES"), 2, WAY);
            row += 18.;
        }
        if let Some(z) = floor {
            canvas.text([0., row], &format!("FLOOR AT {z:.1} M"), 2, [235; 3]);
        }
        // A bar of a round length.
        let long = [1., 2., 5., 10., 20., 50., 100., 200., 500., 1000.];
        let long = long.into_iter().find(|l| l * scale > 60.).unwrap_or(2000.);
        let (x, y) = (w - 16., h - 12.);
        canvas.line([x - long * scale, y], [x, y], 6., 0., PAPER);
        canvas.line([x - long * scale, y], [x, y], 3., 0., [235; 3]);
        let label = [x - 0.5 * long * scale, y - 14.];
        canvas.text(label, &format!("{long} M"), 2, [235; 3]);
    }
}

/// Slopes darker, cut walls light, lava bright.
fn shade(
    canvas: &mut Canvas,
    from: &Camera,
    probe: &theo_render::Probe,
    cut: bool,
    heat: &HashMap<u16, Heat>,
) {
    let [w, h] = canvas.size.map(|n| n as usize);
    // One ray may slip through a seam, so most of them decide.
    let ways = [0.38, 1.9, 2.8, 4.1, 5.5].map(|a| {
        let (s, c) = libm::sincos(a);
        Vec3::new(c, s, 0.05)
    });
    let rows = canvas.pixels.chunks_mut(4 * w).enumerate();
    let _ = theo_geom::try_parts(
        rows,
        w * h,
        |_| 1,
        |_, (j, row)| {
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let (u, v) = (i as f64 + 0.5, j as f64 + 0.5);
                let (at, down) = from.sight(u / w as f64, v / h as f64);
                let hit = probe.cast(at, down).filter(|_| p[3] > 0);
                let inside =
                    |d: &&Vec3| probe.cast(at, **d).is_some_and(|h| h.normal.dot(**d) > 0.);
                let solid = cut && ways.iter().filter(inside).count() > 2;
                let hot = hit.as_ref().and_then(|h| heat.get(&h.object_id));
                if let Some(color) = hot.filter(|_| !solid).map(|h| h.color()) {
                    for (c, v) in p.iter_mut().zip(color) {
                        *c = v as u8;
                    }
                    p[3] = 255;
                    continue;
                }
                for (c, paper) in p.iter_mut().zip(PAPER) {
                    *c = match &hit {
                        _ if solid => 205,
                        Some(h) => {
                            let light = 0.32 + 0.42 * h.normal.z.max(0.) + 0.1 * h.normal.x;
                            (f64::from(*c) * light).clamp(0., 255.).round() as u8
                        }
                        None => paper,
                    };
                }
                p[3] = 255;
            }
            Ok::<_, std::convert::Infallible>(())
        },
    );
}
