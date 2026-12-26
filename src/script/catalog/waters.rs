//! Lakes, sea, canals and rivers with a bed of their own. The blocks are
//! written after all other lines, because they need the grid of the ground.
use super::spaces::{block, neat, show};
use super::*;
use crate::generate::basin::{Basin, Kind, Plan};
use crate::script::build::garden::pool;
use crate::script::words::{Rng, seed};
use serde_json::json;
use theo_geom::Vec3;

/// A water line that waits for the end of the script.
#[derive(Clone)]
pub(super) struct Later {
    line: usize,
    cmd: String,
    tail: String,
    unit: Unit,
    /// Part of a landscape, always on open ground.
    own: bool,
}

/// Lines for this file. A `river` without a bed stays as it was.
pub(super) fn natural(cmd: &str, tail: &str) -> bool {
    let has = |k: &str| tail.split_ascii_whitespace().any(|s| s.starts_with(k));
    matches!(cmd, "lake" | "pond" | "sea" | "canal" | "basin")
        || cmd == "river" && (has("course=") || has("depth="))
}

/// `water=lava` makes a lake or river of molten rock.
const LAVA: &str = "lava";

/// Colour after `distance` metres of water and the light it scatters.
fn tint(name: &str) -> Result<(String, f64, String)> {
    let known = match name {
        "clear" => ("6fb0aa", 2.4, "2f6a6e"),
        "green" => ("86a05c", 1.3, "3c5a2c"),
        "dark" => ("66644e", 1., "1d2822"),
        "turquoise" => ("58cbc4", 2.6, "1f7f86"),
        "blue" => ("4585a8", 2.2, "163f5c"),
        LAVA => ("ff7a2a", 0.2, "2a1008"),
        _ => {
            let hex = u32::from_str_radix(name, 16)
                .ok()
                .filter(|_| name.len() == 6)
                .ok_or_else(|| {
                    error("use water=clear, green, dark, turquoise, blue, lava or a colour like 3f7f86")
                        .detail("option", "water")
                })?;
            let half = [16, 8, 0].map(|s| ((hex >> s) & 255) / 2);
            let scatter = format!("{:02x}{:02x}{:02x}", half[0], half[1], half[2]);
            return Ok((name.to_owned(), 1.4, scatter));
        }
    };
    Ok((known.0.into(), known.1, known.2.into()))
}
/// Dry and wet colour of a shore, its grain and contrast.
type Shore = (&'static str, &'static str, f64, f64);
/// The dry part of a shore with the soil of a cover, like the ground beside it.
const SOIL: &str = "ground=";
fn ground(name: &str) -> Result<Shore> {
    Ok(match name {
        "gravel" => ("9b9078", "625a49", 5.2, 0.5),
        "sand" => ("d3bd91", "93805c", 2.4, 0.18),
        "mud" => ("6d5c40", "433824", 2.1, 0.4),
        "rock" => ("85807a", "504c47", 1.4, 0.5),
        "beach" => ("ground=sand", "93805c", 2.4, 0.18),
        "basalt" => ("3b3634", "1c1817", 1.7, 0.5),
        _ => {
            let why = "use shore=gravel, sand, mud or rock, also basalt or beach";
            return Err(error(why).detail("option", "shore"));
        }
    })
}

/// What a line leaves for the shared second half.
struct Body {
    id: String,
    basin: Basin,
    /// Words of the shape line, without the options that Basin repeats.
    words: String,
    tint: (String, f64, String),
    lava: bool,
    shore: Option<Shore>,
    stones: f64,
    reeds: f64,
    foam: f64,
    /// Height of the walls of a canal over the ground and their material.
    rim: f64,
    wall: Option<String>,
}

/// Triangles that the ground may spend on the shores of a scene.
const FINE: f64 = 60_000.;
/// A shore needs this many squares, or it shows the grid of the ground.
const SHORE: f64 = 2.6;
/// Side of the squares of the ground along a shore of `long` metres. They
/// get small enough for a natural bank as long as `most` triangles suffice.
fn split(cell: f64, bank: f64, long: f64, most: f64) -> f64 {
    let mut part = cell;
    for _ in 0..4 {
        let half = 0.5 * part;
        let count = 2. * long * (bank.max(SHORE * half) + 1.6 * cell) / (half * half);
        if SHORE * part <= bank || part <= 0.3 || count > most {
            break;
        }
        part = half;
    }
    part
}

/// Metres between two samples of a ground with these options.
pub(super) fn grain(tail: &str) -> f64 {
    let read = |k: &str| {
        let mark = if tail.starts_with('{') {
            format!("\"{k}\":")
        } else {
            format!("{k}=")
        };
        let rest = tail.split_once(&mark)?.1.trim_start();
        let end = rest.find([' ', ',', '}']).unwrap_or(rest.len());
        rest[..end].parse::<f64>().ok()
    };
    read("size").unwrap_or(24.) / read("cells").unwrap_or(24.).max(1.)
}

impl Area {
    /// What the whole script says about its ground, before the first line.
    pub(super) fn survey(&mut self, raw: &str) {
        let mut unit = Unit::default();
        for (i, line) in raw.lines().enumerate() {
            let (cmd, tail) = head(line);
            match cmd {
                "unit" => unit = Unit::parse(tail).unwrap_or(unit),
                "ground" | "biome" => self.grounded = true,
                "hill" => self.hilly = true,
                "landscape" => (self.grounded, self.wide) = (true, true),
                "building" | "tower" | "dungeon" => self.wide = true,
                "studio" | "light" | "lighting" => self.lit = true,
                _ if natural(cmd, tail) => self.lakes.push(Later {
                    line: i + 1,
                    cmd: cmd.to_owned(),
                    tail: tail.to_owned(),
                    unit,
                    own: false,
                }),
                _ => {}
            }
        }
    }
    /// The plan of a water in open ground. A wrong line is reported later.
    pub(super) fn lake(&self, later: &Later, cell: f64) -> Option<Plan> {
        let mut basin = self.read(later, cell, self.lakes.len()).ok()?.basin;
        basin.water = later.cmd.clone();
        basin.plan().ok()
    }
    /// Whether a position lies on the floor of a hall or building.
    fn indoor(&self, x: f64, y: f64) -> bool {
        let inside = |q: &[[f64; 2]; 4]| {
            (0..4).all(|i| {
                let (a, b) = (q[i], q[(i + 1) % 4]);
                (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) > 0.
            })
        };
        let rooms = self.houses.iter().flat_map(|h| &h.rooms);
        self.floors.iter().chain(rooms).any(inside)
    }
    /// A water that belongs to a landscape.
    pub(super) fn own_water(&mut self, cmd: &str, tail: &str) -> Later {
        let later = Later {
            line: self.line,
            cmd: cmd.to_owned(),
            tail: tail.to_owned(),
            unit: Unit::Metre,
            own: true,
        };
        self.waters.push(later.clone());
        later
    }
    pub(super) fn later(&mut self, cmd: &str, tail: &str) {
        if !self.camera && !self.rooms {
            self.camera = true;
            self.overlook = true;
        }
        self.waters.push(Later {
            line: self.line,
            cmd: cmd.to_owned(),
            tail: tail.to_owned(),
            unit: self.unit,
            own: false,
        });
    }

    /// Metres between two samples of the ground, if there is one.
    fn grain(&self) -> Option<f64> {
        let mut lines = self.text.lines().rev();
        lines.find_map(|l| l.strip_prefix("ground ")).map(grain)
    }

    pub(super) fn waters(&mut self) -> Result<()> {
        let all = std::mem::take(&mut self.waters);
        if all.is_empty() {
            return Ok(());
        }
        let grain = self.grain();
        let mut own = None;
        if grain.is_none() && !self.rooms {
            // A water without any ground brings its own.
            let mut reach = 24_f64;
            for w in &all {
                let body = self.read(w, 1., 1).map_err(|e| e.detail("line", w.line))?;
                let plan = body.basin.plan()?;
                let [lo, hi] = plan.frame();
                let b = &plan.basin;
                for p in [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]] {
                    let p = plan.world(if b.kind == Kind::Sea {
                        [p[0] * 0.5, p[1].min(20.)]
                    } else {
                        p
                    });
                    reach = reach.max(p[0].abs().max(p[1].abs()) + 2.2 * b.bank + 12.);
                }
            }
            let size = neat(reach.min(250.).ceil());
            let cells = self.quality.pick(28, 72, 120);
            own = Some((size, cells));
        }
        if let Some((size, cells)) = own {
            self.line = all[0].line;
            self.emit(&format!(
                "unit m\nground size={size} cells={cells} base=1 relief=.7 collision=true"
            ))?;
        }
        let cell = grain.or(own.map(|(s, c)| s / c as f64)).unwrap_or(0.);
        let mut ids = BTreeSet::new();
        let count = all.len();
        for w in all {
            self.line = w.line;
            let mut body = self
                .read(&w, cell, count)
                .map_err(|e| e.detail("line", w.line))?;
            let base = body.id.clone();
            let mut n = 2;
            while !ids.insert(body.id.clone()) {
                body.id = format!("{base}{n}");
                n += 1;
            }
            let kind = if body.lava { "Lava" } else { "Water" };
            body.basin.water = format!("{}{kind}", body.id);
            let made = self.metric(|s| {
                s.palette()?;
                s.body(body)
            });
            made.map_err(|e| e.detail("line", w.line))?;
        }
        Ok(())
    }

    /// `shared` waters divide the fine squares of the ground among them.
    fn read(&self, later: &Later, cell: f64, shared: usize) -> Result<Body> {
        let w = &mut Words::parse(&later.tail, later.unit)?;
        let cmd = later.cmd.as_str();
        let kind = match cmd {
            "sea" => Kind::Sea,
            "canal" | "basin" => Kind::Canal,
            "river" => Kind::River,
            _ => Kind::Lake,
        };
        let mut name = cmd[..1].to_uppercase();
        name += &cmd[1..];
        let id = ident(w.pop("id").unwrap_or(&name))?.to_owned();
        if id.len() > 40 {
            return Err(error("use an id of at most 40 characters"));
        }
        let mut wild = false;
        let mut course = vec![];
        let mut size = [0.; 2];
        let mut at = Vec3::ZERO;
        let mut yaw = 0.;
        match kind {
            Kind::River => {
                wild = match w.name()? {
                    "mountain" => true,
                    "stream" => false,
                    _ => return Err(error("use river mountain or stream")),
                };
                let width = w.limited_len("width", 4., 0.7, 60.)?;
                if let Some(list) = w.pop("course") {
                    for s in list.split('|') {
                        let n = s.matches(',').count();
                        let [x, y, k] = if n == 1 {
                            let [x, y] = w.unit.list(s)?;
                            [x, y, width]
                        } else {
                            w.unit.list(s).map_err(|_| {
                                error("use course=x,y|x,y|... from the spring to the mouth, with an optional third number for the width")
                                    .detail("option", "course")
                            })?
                        };
                        course.push([x, y, k]);
                    }
                    if !(2..=64).contains(&course.len()) {
                        return Err(
                            error("give a course of 2 to 64 points").detail("option", "course")
                        );
                    }
                } else {
                    for (x, y, k) in [
                        (0., 21., 1.),
                        (0.6, 9., 1.05),
                        (-0.9, -1., 0.9),
                        (0.7, -10., 1.1),
                        (2.9, -21., 1.2),
                    ] {
                        course.push([x, y, neat(k * width)]);
                    }
                    at = Vec3::new(5.69 + width * 0.5, -2.91, 0.);
                }
            }
            Kind::Sea => {
                size = if w.has() {
                    w.unit.list(w.next("width,depth")?)?
                } else {
                    [260., 400.]
                };
                if size.iter().any(|v| !(20.0..=2000.).contains(v)) {
                    return Err(error("use a width and depth of 20 to 2000 m"));
                }
            }
            _ => {
                size = w.unit.list(w.next("width,depth")?)?;
                let [lo, hi] = if kind == Kind::Lake {
                    [2., 600.]
                } else {
                    [0.6, 600.]
                };
                if size.iter().any(|v| !(lo..=hi).contains(v)) {
                    return Err(error(format!("use a width and depth of {lo} to {hi} m")));
                }
            }
        }
        let small = if kind == Kind::River {
            course.iter().fold(f64::INFINITY, |m: f64, p| m.min(p[2]))
        } else {
            size[0].min(size[1])
        };
        at = w.position("at", at)?;
        yaw = w.opt("yaw", yaw)?;
        // Beside open ground only waters within the walls stand on a floor.
        // The course of a river and the beach of a sea say more than `at`.
        let open = later.own || matches!(kind, Kind::Sea | Kind::River);
        let rooms = self.rooms && (!self.grounded || !open && self.indoor(at.x, at.y));
        let raised = rooms && !open;
        if rooms && !raised {
            return Err(error(format!(
                "{cmd} needs open ground, use pond, basin or canal beside hall, cave and canyon"
            )));
        }
        let pond = cmd == "pond";
        let rim = match kind {
            Kind::Canal if raised => w.limited_len("rim", 0.45, 0.1, 2.)?,
            Kind::Canal => w.limited_len("rim", 0.12, 0., 2.)?,
            _ => 0.42,
        };
        let lift = if raised { rim } else { 0. };
        let mut drop = match kind {
            Kind::Sea => 0.8,
            Kind::Canal => 0.35,
            Kind::Lake if pond => 0.13,
            Kind::Lake => 0.2,
            Kind::River => 0.18,
        };
        if raised {
            drop = (0.25 * rim).min(0.12);
        }
        let depth = match kind {
            Kind::Sea => 6.,
            Kind::Canal => 1.2,
            Kind::Lake if pond => (0.14 * small).clamp(0.35, 0.9),
            Kind::Lake => (0.09 * small).clamp(0.6, 4.),
            Kind::River => (0.16 * small).clamp(0.25, 1.4),
        };
        let mut depth = w.limited_len("depth", depth, 0.1, 40.)?;
        if raised {
            // It stands on the floor and cannot be deeper than its rim.
            depth = depth.min(rim - drop - 0.05).max(0.03);
        }
        let bank = match kind {
            Kind::Sea => w.limited_len("beach", 10., 2., 80.)?,
            Kind::Canal => w.limited_len("bank", if raised { 0.35 } else { 0.9 }, 0.1, 20.)?,
            _ => {
                let bank = if kind == Kind::River {
                    0.4 + 0.2 * small
                } else {
                    0.06 * small
                };
                let bank = bank.clamp(0.6, 2.2);
                w.limited_len("bank", if raised { 0.9 } else { bank }, 0.3, 40.)?
            }
        };
        // The bare shore hides the first sloping cells of the ground.
        let mut fine = 0.;
        let bank = if raised {
            bank
        } else {
            let long = match kind {
                Kind::River => {
                    let pairs = course.windows(2);
                    2.2 * pairs
                        .map(|p| libm::hypot(p[1][0] - p[0][0], p[1][1] - p[0][1]))
                        .sum::<f64>()
                }
                Kind::Sea => 1.1 * size[0],
                Kind::Canal => 2. * (size[0] + size[1]),
                Kind::Lake => 1.7 * (size[0] + size[1]),
            };
            let part = split(cell, bank, long, FINE / shared.max(1) as f64);
            if part < cell {
                fine = neat(part + 1e-3);
            }
            bank.max(SHORE * part)
        };
        let falls = if kind == Kind::River {
            w.whole("waterfalls", if wild { 2 } else { 0 }, 8)?
        } else {
            0
        };
        let step = if kind == Kind::River {
            w.limited_len("step", 1.1, 0.3, 12.)?
        } else {
            0.
        };
        let waves = match kind {
            Kind::Sea => w.limited_len("waves", 0.34, 0., 1.5)?,
            Kind::Lake if !raised => {
                w.limited_len("waves", if pond { 0. } else { 0.012 }, 0., 0.3)?
            }
            _ => 0.,
        };
        let even = kind == Kind::Sea && w.flag("even")?;
        let speed = match kind {
            Kind::River => w.limited("speed", if wild { 1.5 } else { 0.7 }, 0., 8.)?,
            Kind::Canal if cmd == "canal" => w.limited("speed", 0.15, 0., 8.)?,
            _ => 0.,
        };
        let rough = if kind == Kind::Canal {
            0.
        } else {
            w.limited("rough", 0.5, 0., 1.)?
        };
        let colour = match kind {
            Kind::Sea => "turquoise",
            Kind::Lake if pond => "green",
            Kind::Canal if raised => "turquoise",
            _ => "clear",
        };
        let colour = w.pop("water").unwrap_or(colour);
        let lava = colour == LAVA;
        if lava && (raised || matches!(kind, Kind::Sea | Kind::Canal)) {
            return Err(
                error("water=lava works for lake, pond and river").detail("option", "water")
            );
        }
        let tint = tint(colour)?;
        // Heights of the ground below a stream that runs down a slope.
        let mut grade: Vec<f64> = match w.pop("grade") {
            Some(s) if kind == Kind::River => {
                (s.split(',').map(|z| w.unit.len(z))).collect::<Result<_>>()?
            }
            Some(_) => return Err(error("grade= is for a river").detail("option", "grade")),
            None => vec![],
        };
        if !grade.is_empty() && falls > 0 {
            return Err(error("a river with grade= has no waterfalls").detail("option", "grade"));
        }
        grade.iter_mut().for_each(|z| *z = neat(*z));
        let shore = if kind == Kind::Canal {
            None
        } else {
            let usual = if kind == Kind::Sea {
                "sand"
            } else if lava {
                "basalt"
            } else if pond {
                "mud"
            } else {
                "gravel"
            };
            Some(ground(w.pop("shore").unwrap_or(usual))?)
        };
        let [mut stones, mut reeds] = [0.; 2];
        if kind != Kind::Canal {
            stones = w.limited("stones", if kind == Kind::Sea { 0.3 } else { 1. }, 0., 3.)?;
            let green = kind == Kind::Lake && !raised && !lava;
            reeds = w.limited(
                "reeds",
                if green {
                    1.
                } else if kind == Kind::River && !wild && !lava {
                    0.4
                } else {
                    0.
                },
                0.,
                3.,
            )?;
        }
        let foam = match kind {
            Kind::River if wild => 0.2,
            Kind::River => 0.08,
            _ => 0.,
        };
        let start = match w.pop("seed") {
            Some(s) => s
                .parse()
                .map_err(|_| error("expected unsigned 32-bit seed"))?,
            None => seed(&id, later.line as u32),
        };
        let wall = if kind == Kind::Canal {
            w.pop("wall")
                .map(|m| ident(m).map(str::to_owned))
                .transpose()?
        } else {
            None
        };
        std::mem::take(w).finish()?;
        let shape = match kind {
            Kind::River => {
                let points: Vec<_> = course.iter().map(|p| show(*p)).collect();
                let slope: Vec<_> = grade.iter().map(f64::to_string).collect();
                let slope = if slope.is_empty() {
                    String::new()
                } else {
                    format!(" grade={}", slope.join(","))
                };
                format!(
                    "river {} falls={falls} step={}{slope}",
                    points.join(" "),
                    neat(step)
                )
            }
            kind => {
                let name = match kind {
                    Kind::Lake => "lake",
                    Kind::Sea => "sea",
                    _ => "canal",
                };
                format!("{name} {},{}", neat(size[0]), neat(size[1]))
            }
        };
        let mut words = format!(
            "{shape} depth={} bank={} drop={} rough={rough} waves={} speed={speed} raised={} seed={start}",
            neat(depth),
            neat(bank),
            neat(drop),
            neat(waves),
            neat(lift)
        );
        if even {
            words += " even=true";
        }
        // Read the numbers back, so that both uses see the same digits.
        let mut again = Words::parse(&words, Unit::Metre)?;
        again.pop("seed");
        let mut basin = pool::parse(&mut again, start, "Water")?;
        basin.at = [at.x, at.y, neat(at.z + lift)];
        basin.yaw = yaw;
        basin.fine = fine;
        Ok(Body {
            id,
            basin,
            words,
            tint,
            lava,
            shore,
            stones,
            reeds,
            foam,
            rim,
            wall,
        })
    }

    fn body(&mut self, body: Body) -> Result<()> {
        let q = self.quality;
        let Body {
            id, basin, words, ..
        } = &body;
        let plan = basin.clone().plan()?;
        let b = &plan.basin;
        let at = show(b.at);
        let yaw = neat(b.yaw);
        let level = b.at[2] - b.drop;
        let fine = if b.fine > 0. {
            format!(" fine={}", neat(b.fine))
        } else {
            String::new()
        };
        self.emit(&format!(
            "dig {words} at={at} yaw={yaw} water={}{fine}",
            b.water
        ))?;
        self.emit(&self.look(&body, &plan))?;
        let cells = q.pick(10, 18, 30);
        if let Some((dry, wet, grain, contrast)) = body.shore {
            // The line of a river changes with its falls.
            let line = if b.falls == 0 && b.grade.is_empty() {
                format!(" wet={},.14", neat(level + 0.04))
            } else {
                String::new()
            };
            let dry = if dry.starts_with(SOIL) {
                dry.to_owned()
            } else {
                format!(
                    "{dry} detail=stone frequency={grain} contrast={contrast} variation=.2 bump=.17 rough=.93 smooth=60{line}"
                )
            };
            self.emit(&format!(
                "mat {id}Shore {dry}
mat {id}Bed {wet} detail=stone frequency={grain} contrast={contrast} bump=.2 rough=.62 smooth=60
model {id}Ground at={at} yaw={yaw}
  bed {id}Shore/{id}Bed {words} cells={cells}
end"
            ))?;
        } else {
            self.walls(id, &plan, body.rim, body.wall.as_deref())?;
        }
        self.emit(&format!(
            "model {0} at={at} yaw={yaw}\n  pool {0} {words} cells={cells}\nend",
            b.water
        ))?;
        if body.lava {
            self.emit(&format!(
                "mat {id}Crust 2b2523 detail=stone frequency=2.3 contrast=.55 bump=.4 rough=.88 smooth=24
model {id}Plates at={at} yaw={yaw}
  crust {id}Crust {words} plates={}
end",
                q.pick(150, 450, 900)
            ))?;
        }
        let drops = q.pick(12, 60, 140);
        let sheet = format!("cascade {id}Fall {words} cells={cells} drops={drops} foam=Foam");
        let far = plan.frame().iter().flatten().any(|v| v.abs() > 90.);
        if b.falls > 0 && !far {
            self.emit(&format!(
                "model {id}Falls at={at} yaw={yaw}\n  {sheet}\nend"
            ))?;
        }
        // Thin sheets keep their shape only near the origin of a model.
        for (i, lip) in plan.lips.iter().enumerate().filter(|_| far) {
            let n = i + 1;
            let [x, y] = plan.world(pool::station(&plan, lip - 0.01).at);
            self.emit(&format!(
                "model {id}Falls{n} at={} yaw={yaw}\n  {sheet} fall={n}\nend",
                show([x, y, b.at[2]])
            ))?;
        }
        self.plants(&body, &plan)?;
        if std::mem::take(&mut self.overlook) {
            self.view(&plan)?;
        }
        Ok(())
    }

    /// The material of the surface and of its falls.
    fn look(&self, body: &Body, plan: &Plan) -> String {
        let b = &plan.basin;
        if body.lava {
            return self.molten(plan);
        }
        let (colour, distance, scatter) = &body.tint;
        let (scale, bump) = match b.kind {
            Kind::Sea => (0.75, 0.075),
            Kind::River => (1.9, 0.05 + 0.02 * b.speed.min(2.)),
            _ => (1.3, 0.03),
        };
        let (s, c) = libm::sincos(b.yaw.to_radians());
        // The average current. Engines follow the course itself.
        let flow = match b.kind {
            Kind::River => {
                let [a, z] = [
                    plan.stations[0].at,
                    plan.stations[plan.stations.len() - 1].at,
                ];
                let d = [z[0] - a[0], z[1] - a[1]];
                let l = libm::hypot(d[0], d[1]).max(1e-6);
                d.map(|v| v / l * b.speed)
            }
            Kind::Canal if b.size[1] >= b.size[0] => [0., -b.speed],
            Kind::Canal => [-b.speed, 0.],
            Kind::Sea => [0., -0.4],
            Kind::Lake => [0.05, 0.02],
        };
        let world = [flow[0] * c - flow[1] * s, flow[0] * s + flow[1] * c].map(neat);
        let shore = match b.kind {
            Kind::Sea => 0.3,
            Kind::River => 0.05 + 0.02 * b.speed.min(2.),
            // Calm water ends without a white line.
            Kind::Lake | Kind::Canal => 0.,
        };
        let mut water = json!({"color":"cfe3e5","roughness":0.05,"smooth":70,
            "detail":{"pattern":"current","scale":scale,"bump":neat(bump),"contrast":0.05,"variation":0.02,
                "flow":{"velocity":[world[0],world[1],0.],"foam":body.foam,"color":"e4eeee",
                    "streaks":if b.kind == Kind::River {0.35} else {0.},"shore":neat(shore),"live":true}},
            "transmission":{"ior":1.333,"amount":0.94,"attenuation":colour,"distance":distance,
                "thickness":neat(b.depth),"scatter":scatter}});
        if b.kind == Kind::Sea && b.waves > 0. {
            let crest = b.at[2] - b.drop + 0.62 * b.waves;
            water["detail"]["flow"]["crest"] = json!([neat(crest), neat(1.3 * b.waves)]);
        }
        let mut text = format!("material {}Water {water}", body.id);
        if b.falls > 0 {
            let fall = json!({"color":"c3d6d8","roughness":0.12,"smooth":60,
                "detail":{"pattern":"current","scale":1.7,"bump":0.09,"contrast":0.08,"variation":0.05,
                    "axis":[neat(world[0]),neat(world[1] + 1e-3),0.],
                    "flow":{"velocity":[neat(0.2*world[0]),neat(0.2*world[1]),-3.2],"foam":0.68,"streaks":0.92,
                        "color":"eef4f4","live":true}},
                "transmission":{"ior":1.333,"amount":0.9,"attenuation":colour,"distance":0.4,"thickness":0.05,"scatter":scatter}});
            text += &format!("\nmaterial {}Fall {fall}", body.id);
        }
        text
    }

    /// Glowing rock below a dark skin that tears open and drifts.
    fn molten(&self, plan: &Plan) -> String {
        let b = &plan.basin;
        let lava = json!({"color":"2a1a14","roughness":0.7,"smooth":70,"emission":[1.5,0.17,0.006],
            "detail":{"pattern":"current","scale":neat((3.2 / plan.reach()).clamp(0.35, 1.5)),"bump":0.09,
                "contrast":0.2,"variation":0.1,
                "flow":{"velocity":[0.03,-0.05,0.],"foam":0.74,"color":"1d1412","streaks":0.,"shore":0.,"live":true}}});
        format!("material {} {lava}", b.water)
    }

    /// Floor, walls and coping of a canal or basin.
    fn walls(&mut self, id: &str, plan: &Plan, rim: f64, mat: Option<&str>) -> Result<()> {
        let b = &plan.basin;
        let [x, y] = b.size.map(|v| 0.5 * v);
        let k = b.bank;
        let raised = b.raised > 0.;
        let core = mat.unwrap_or("ThSlate");
        let coping = mat.unwrap_or("ThCut");
        let top = if raised { 0. } else { rim };
        let cap = 0.14_f64.min(0.4 * (b.drop + b.depth));
        let floor = -b.drop - b.depth;
        let low = if raised { -b.raised } else { floor - 0.3 };
        let mut s = format!(
            "model {id}Walls at={} yaw={} colliders=256\n",
            show(b.at),
            neat(b.yaw)
        );
        s += &block(core, [-x, -y, low], [x, y, floor]);
        let mut wall = |a: [f64; 2], c: [f64; 2]| {
            // Blocks of about a metre with fine joints on one core.
            s += &block(core, [a[0], a[1], low], [c[0], c[1], top - cap]);
            let along = usize::from(c[1] - a[1] > c[0] - a[0]);
            let length = c[along] - a[along];
            let n = (length / 1.2).round().clamp(1., 60.) as usize;
            for i in 0..n {
                let [mut p, mut r] = [a, c];
                p[along] = a[along] + length * i as f64 / n as f64 + 0.006;
                r[along] = a[along] + length * (i + 1) as f64 / n as f64 - 0.006;
                // The coping reaches a little over the water.
                let other = 1 - along;
                if a[other] < 0. {
                    r[other] += 0.05;
                } else {
                    p[other] -= 0.05;
                }
                s += &block(coping, [p[0], p[1], top - cap], [r[0], r[1], top]);
            }
        };
        wall([-x - k, -y - k], [-x, y + k]);
        wall([x, -y - k], [x + k, y + k]);
        wall([-x, -y - k], [x, -y]);
        wall([-x, y], [x, y + k]);
        s += "end";
        self.emit(&s)
    }

    /// Stones, pebbles, reeds and grass along the shore.
    fn plants(&mut self, body: &Body, plan: &Plan) -> Result<()> {
        let b = &plan.basin;
        if b.kind == Kind::Canal {
            return Ok(());
        }
        let q = self.quality;
        let mut rng = Rng(b.seed ^ 0x51ab_90f3);
        let mut s = String::new();
        // Places along the shore, `inside` metres into the water.
        let length = match b.kind {
            Kind::Lake => {
                let n = plan.shore.len();
                (0..n)
                    .map(|i| {
                        let (p, r) = (plan.shore[i], plan.shore[(i + 1) % n]);
                        libm::hypot(r[0] - p[0], r[1] - p[1])
                    })
                    .sum()
            }
            Kind::Sea => b.size[0].min(120.),
            _ => 2. * plan.stations.last().map_or(0., |s| s.run),
        };
        let place = |t: f64, inside: f64| -> [f64; 2] {
            match b.kind {
                Kind::Lake => {
                    let n = plan.shore.len();
                    let i = (t * n as f64) as usize % n;
                    let p = plan.shore[i];
                    let r = libm::hypot(p[0], p[1]);
                    p.map(|v| v * (1. - inside / r))
                }
                Kind::Sea => plan.beach((t - 0.5) * length, inside),
                _ => {
                    let left = t < 0.5;
                    let run = (2. * t).fract() * 0.5 * length;
                    let st = pool::station(plan, run);
                    let o = (st.half - inside) * if left { 1. } else { -1. };
                    [st.at[0] - st.dir[1] * o, st.at[1] + st.dir[0] * o]
                }
            }
        };
        let mut old = vec![];
        let mut put = |name: &str, p: [f64; 2], z: f64, rng: &mut Rng, scale: f64| {
            let [x, y] = plan.world(p);
            let yaw = rng.between(0., 360.).round();
            // The shore has only so many corners, two could meet in one.
            let same = |o: &(String, [f64; 3])| {
                let [u, v, turn] = o.1;
                o.0 == name && libm::hypot(u - x, v - y) < 0.01 && (turn - yaw).abs() < 2.
            };
            if old.iter().any(same) {
                return;
            }
            old.push((name.to_owned(), [x, y, yaw]));
            s += &format!(
                "put {name} {} yaw={yaw} scale={}\n",
                show([x, y, b.at[2] + z]),
                (scale * 1000.).round() / 1000.
            );
        };
        // Clusters look natural, even spacing like a necklace.
        let dense = |t: f64, salt: u32| {
            crate::generate::basin::noise(t * length / 6., 0.5, b.seed ^ salt) > -0.25
        };
        let mut used = [0_usize; 5];
        let amount = |per: f64, k: f64, max: f64| (length / per * k).round().min(max) as usize;
        for _ in 0..amount(
            if b.kind == Kind::River { 0.7 } else { 1.15 },
            body.stones,
            260.,
        ) {
            let t = rng.unit();
            if !dense(t, 11) {
                continue;
            }
            let big = rng.unit().powi(4);
            let inside = rng.between(-0.55 * b.bank.min(2.), 0.35 + 0.5 * big);
            let p = place(t, inside);
            let z = plan.bed(p, plan.spot(p));
            put(
                "ThShoreStone",
                p,
                z - 0.02,
                &mut rng,
                0.22 + 0.36 * rng_share(t) + 1.1 * big,
            );
            used[0] += 1;
        }
        for _ in 0..amount(1.6, body.stones, 160.) {
            let t = rng.unit();
            let p = place(t, rng.between(-0.6 * b.bank.min(3.), 0.3));
            let z = plan.bed(p, plan.spot(p));
            let scale = rng.between(0.5, 1.2);
            put("ThPebbles", p, z, &mut rng, scale);
            used[1] += 1;
        }
        for _ in 0..amount(0.9, body.reeds, 240.) {
            let t = rng.unit();
            if !dense(t, 23) || !dense(t, 37) {
                continue;
            }
            let p = place(t, rng.between(-0.25, 0.75));
            let z = plan.bed(p, plan.spot(p));
            let scale = rng.between(0.6, 1.15);
            put("ThReeds", p, z, &mut rng, scale);
            used[2] += 1;
        }
        if b.raised == 0. && b.kind != Kind::Sea && !body.lava {
            for _ in 0..amount(0.55, 1., 420.) {
                let t = rng.unit();
                let bank = plan.spot(place(t, -b.bank)).bank;
                let p = place(t, -bank * rng.between(0.95, 1.4));
                let spot = plan.spot(p);
                if spot.inside > -0.8 * bank {
                    continue;
                }
                let scale = rng.between(0.6, 1.5);
                put("ThTuft", p, spot.ramp - 0.04, &mut rng, scale);
                used[3] += 1;
            }
        }
        if body.id.starts_with("Pond") && body.reeds > 0. {
            for _ in 0..amount(4., 1., 40.) {
                let p = place(rng.unit(), rng.between(0.7, 0.45 * plan.reach().max(1.6)));
                if plan.spot(p).inside < 0.4 {
                    continue;
                }
                let scale = rng.between(0.7, 1.2);
                put("ThLily", p, 0.006 - b.drop, &mut rng, scale);
                used[4] += 1;
            }
        }
        if b.kind == Kind::River {
            // Rocks beside each fall, at its foot and in the current.
            for &lip in &plan.lips {
                let st = pool::station(plan, lip + 0.1);
                for side in [-1., 1.] {
                    for (o, a, k) in [(1.02, 0.1, 1.25), (0.94, 0.95, 0.8), (1.22, -0.5, 1.)] {
                        let o = side * st.half * o;
                        let p = [
                            st.at[0] - st.dir[1] * o + st.dir[0] * a,
                            st.at[1] + st.dir[0] * o + st.dir[1] * a,
                        ];
                        let z = st.level - b.drop + if a > 0.5 { 0. } else { 0.35 * b.step };
                        let scale = k * b.step.sqrt() * rng.between(0.9, 1.25);
                        put("ThShoreStone", p, z, &mut rng, scale);
                        used[0] += 1;
                    }
                }
            }
            for _ in 0..amount(7., body.stones, 60.) {
                let run = rng.unit() * 0.5 * length;
                if plan.lips.iter().any(|l| (run - l).abs() < 1.2) {
                    continue;
                }
                let st = pool::station(plan, run);
                let o = rng.between(-0.75, 0.75) * st.half;
                let p = [st.at[0] - st.dir[1] * o, st.at[1] + st.dir[0] * o];
                let scale = (0.3 + 0.24 * st.half) * rng.between(0.6, 1.2);
                put(
                    "ThShoreStone",
                    p,
                    st.level - b.drop - 0.12 * scale,
                    &mut rng,
                    scale,
                );
                used[0] += 1;
            }
        }
        let sides = q.pick(7, 9, 13);
        let mut models = String::new();
        if body.lava {
            // Black stones of their own beside those of other waters.
            s = s
                .replace("put ThShoreStone ", "put ThClinker ")
                .replace("put ThPebbles ", "put ThCinder ");
            for (k, name, shape) in [
                (
                    0,
                    "ThClinker",
                    format!(
                        "strata {0}Crust .5,.42,.36 beds=2 sides={1} rough=.9 lean=.4 dip=8",
                        body.id,
                        sides + 3
                    ),
                ),
                (
                    1,
                    "ThCinder",
                    format!(
                        "spray {}Crust {} .62,.46,.012 .055,.044,.04 tilt=50 sides=6 at=0,0,.008",
                        body.id,
                        q.pick(8, 18, 26)
                    ),
                ),
            ] {
                if used[k] > 0 && self.named.insert(name.into()) {
                    models +=
                        &format!("model {name} variants={}\n  {shape}\nend\n", used[k].min(3));
                }
                used[k] = 0;
            }
        }
        let bake = if q == Quality::Blockout {
            ""
        } else {
            " bake=auto atlas=256"
        };
        if used[0] > 0 && self.named.insert("ThShoreStone".into()) {
            models += &format!(
                "model ThShoreStone variants={}{bake}\n  boulder ThSlate/ThStone .5,.41,.33 sides={sides} layers=1 wear=.3\nend\n",
                used[0].min(4)
            );
        }
        if used[1] > 0 && self.named.insert("ThPebbles".into()) {
            models += &format!(
                "model ThPebbles variants={}\n  spray ThStone/ThSlate/ThCut {} .62,.46,.012 .055,.044,.026 tilt=16 sides=5 at=0,0,.008\nend\n",
                used[1].min(2),
                q.pick(8, 18, 26)
            );
        }
        if used[2] > 0 && self.named.insert("ThReeds".into()) {
            models += &format!(
                "mat ThReed 6f7f3c detail=foliage frequency=5 rough=.7 bump=.08 contrast=.3\nmat ThStraw a09258 detail=foliage frequency=5 rough=.75 bump=.08 contrast=.3\nmodel ThReeds variants={}\n  reeds ThReed/ThReed/ThStraw {} 1.35 spread=.34 head=ThBark\nend\n",
                used[2].min(3),
                q.pick(9, 18, 28)
            );
        }
        if used[3] > 0 && self.named.insert("ThTuft".into()) {
            models += &format!(
                "asset ThTuft grass height=.3 blades={} variants={}\n",
                q.pick(8, 14, 20),
                used[3].min(2)
            );
        }
        if used[4] > 0 && self.named.insert("ThLily".into()) {
            models += &format!(
                "model ThLily variants={}\n  spray ThMoss/ThFir 7 .42,.42,.001 .13,.12,.004 tilt=2 sides=8\nend\n",
                used[4].min(2)
            );
        }
        self.emit(&models)?;
        self.emit(&s)
    }

    fn view(&mut self, plan: &Plan) -> Result<()> {
        let b = &plan.basin;
        let [_, y] = b.size.map(|v| 0.5 * v);
        let (eye, to) = match b.kind {
            Kind::Sea => ([-9., -9., 2.4], [6., 14., -0.6]),
            Kind::River => {
                let end = plan.stations[plan.stations.len() - 1].run;
                let at = plan.lips.last().copied().unwrap_or(0.55 * end);
                let [p, r] = [
                    pool::station(plan, (at + 9.).min(end)),
                    pool::station(plan, at),
                ];
                let side = p.half + 2.6;
                (
                    [
                        p.at[0] - p.dir[1] * side,
                        p.at[1] + p.dir[0] * side,
                        p.level + 2.1,
                    ],
                    [r.at[0], r.at[1], p.level + 0.3 * b.step],
                )
            }
            _ => (
                [-0.12 * b.size[0], -y - b.bank - 1.4, 1.9],
                [0.05 * b.size[0], -0.35 * y, -0.4],
            ),
        };
        let [e, t] = [eye, to].map(|p| {
            let [x, y] = plan.world([p[0], p[1]]);
            show([x, y, b.at[2] + p[2]])
        });
        self.emit(&format!("camera {e} {t} fov=56"))
    }
}
fn rng_share(t: f64) -> f64 {
    (t * 977.).fract()
}
