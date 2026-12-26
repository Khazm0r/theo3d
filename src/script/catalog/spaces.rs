//! Large spaces with a given free size: hall, cave, canyon and landscape.
//! Dimensions are in metres, the entrance lies towards -Y.
use super::furnish::{Door, Floor, hang::Gate};
use super::goods::doors::Arch;
use super::*;
use crate::generate::downs::{BANK, Downs};
use crate::script::compile::wooded;
use theo_geom::Vec3;

pub(super) const MATERIALS: &str =
    "mat ThRock 8d8478 detail=stone frequency=1.2 contrast=.52 bump=.2 rough=.86 smooth=32
mat ThCliff a4775b detail=stone frequency=.8 contrast=.5 bump=.2 rough=.88 smooth=32
mat ThMount 837d70 detail=stone frequency=.3 contrast=.46 bump=.2 rough=.9 smooth=32 moss=.34
mat ThSoil 75675a detail=stone frequency=1.9 contrast=.4 bump=.09 rough=.95 smooth=30
mat ThSand a88b68 detail=stone frequency=1.9 contrast=.35 bump=.09 rough=.95 smooth=30
mat ThWall b3a48c detail=hewn frequency=1.5 contrast=.26 bump=.5
mat ThFloor 9c8f7c detail=hewn frequency=1.5 bump=.35 rough=.6
mat ThTrim cdbd9e detail=hewn bump=.35
mat ThHouseBoard 8f6844 detail=wood
mat ThHouseBeam 63452e detail=wood age=.2";

/// Lamps in a scene of single halls, caves and canyons.
const LAMPS: usize = 6;
/// Lamps in a scene with a building. Pictures and games choose among them.
const HOUSE_LAMPS: usize = 4096;
/// Room lamps that are lines of light in every picture. Further ones only
/// count where they are near the camera, and leave room for candles.
const LINES: usize = 160;

/// The place of a space in the world.
pub(super) struct Site {
    pub id: String,
    pub at: Vec3,
    pub yaw: f64,
}
impl Site {
    pub fn parse(w: &mut Words<'_>, id: &str) -> Result<Self> {
        let id = ident(w.pop("id").unwrap_or(id))?;
        if id.len() > 40 {
            return Err(error("use an id of at most 40 characters"));
        }
        Ok(Self {
            id: id.to_owned(),
            at: w.position("at", Vec3::ZERO)?,
            yaw: w.opt("yaw", 0.)?,
        })
    }
    pub fn turn(&self, x: f64, y: f64) -> [f64; 2] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        [x * c - y * s, x * s + y * c].map(neat)
    }
    pub fn point(&self, x: f64, y: f64, z: f64) -> String {
        let [a, b] = self.turn(x, y);
        show([self.at.x + a, self.at.y + b, self.at.z + z])
    }
    pub fn put(&self, part: &str, x: f64, y: f64, yaw: f64) -> String {
        let p = self.point(x, y, 0.);
        format!("put {}{part} {p} yaw={}\n", self.id, neat(self.yaw + yaw))
    }
    /// `n` copies along the depth.
    pub fn row(&self, part: &str, n: usize, x: f64, y: f64, step: f64, yaw: f64) -> String {
        if n == 1 {
            return self.put(part, x, y, yaw);
        }
        let [a, b] = self.turn(0., step);
        format!(
            "row {}{part} {n} {} {} yaw={}\n",
            self.id,
            self.point(x, y, 0.),
            show([a, b, 0.]),
            neat(self.yaw + yaw)
        )
    }
}
pub(super) fn neat(x: f64) -> f64 {
    (x * 1e6).round() / 1e6 + 0.
}
pub(super) fn show(p: [f64; 3]) -> String {
    p.map(|x| neat(x).to_string()).join(",")
}
/// A box between two corners.
pub(super) fn block(mat: &str, a: [f64; 3], b: [f64; 3]) -> String {
    let mid = std::array::from_fn(|i| 0.5 * (a[i] + b[i]));
    let size = std::array::from_fn(|i| b[i] - a[i]);
    format!("  box {mat} {} {}\n", show(mid), show(size))
}
/// Trees of a landscape. The first two are the plain ones of the catalog.
const COVERS: [&str; 7] = ["fir", "oak", "none", "spruce", "pines", "leafy", "mixed"];
/// Model, kind and share of each tree in a forest.
fn forest(cover: &str) -> &'static [(&'static str, &'static str, f64)] {
    match cover {
        "spruce" => &[("ThSpruce", "spruce", 1.)],
        "pines" => &[("ThScots", "scots_pine", 1.)],
        "leafy" => &[
            ("ThBeech", "beech", 0.45),
            ("ThOakTree", "oak_tree", 0.3),
            ("ThLinden", "linden", 0.25),
        ],
        "mixed" => &[
            ("ThSpruce", "spruce", 0.5),
            ("ThBeech", "beech", 0.3),
            ("ThScots", "scots_pine", 0.2),
        ],
        _ => &[],
    }
}
pub(super) fn choice<'a>(w: &mut Words<'a>, key: &str, all: &[&'a str]) -> Result<&'a str> {
    let name = w.pop(key).unwrap_or(all[0]);
    if !all.contains(&name) {
        return Err(error(format!("use {key}={}", all.join(", "))).detail("option", key));
    }
    Ok(name)
}
pub(super) fn within(size: Vec3, lo: [f64; 3], hi: [f64; 3]) -> Result<[f64; 3]> {
    let p = size.to_array();
    if (0..3).any(|i| !(lo[i]..=hi[i]).contains(&p[i])) {
        return Err(error(format!(
            "use a width, depth and height from {} to {} m",
            show(lo),
            show(hi)
        )));
    }
    Ok(p)
}

/// An opening in a wall: width, lower and upper edge.
#[derive(Clone, Copy)]
struct Gap {
    width: f64,
    sill: f64,
    top: f64,
}
/// Wall along X from 0 to `length`. The room lies towards -Y of its face.
struct Wall<'a> {
    length: f64,
    height: f64,
    thick: f64,
    arch: &'a str,
    glass: bool,
    stones: usize,
}
impl Wall<'_> {
    /// The solid parts and the arch, which needs no collision of its own.
    fn build(&self, gap: Option<Gap>) -> [String; 2] {
        let (l, h, t) = (self.length, self.height, self.thick);
        let Some(g) = gap else {
            return [block("ThWall", [0., 0., 0.], [l, t, h]), String::new()];
        };
        let [a, b] = [0.5 * (l - g.width), 0.5 * (l + g.width)];
        let mut s = String::new();
        if g.sill > 0. {
            s += &block("ThWall", [a, 0., 0.], [b, t, g.sill]);
        }
        s += &block("ThWall", [0., 0., 0.], [a, t, h]);
        s += &block("ThWall", [b, 0., 0.], [l, t, h]);
        s += &block("ThWall", [a, 0., g.top], [b, t, h]);
        let glass = if self.glass { " glass=ThGlass" } else { "" };
        if self.arch == "flat" {
            if self.glass {
                s += &block("ThGlass", [a, 0.55 * t, g.sill], [b, 0.62 * t, g.top]);
            }
            return [s, String::new()];
        }
        // The spandrel ends where the lintel starts.
        let rim = 0.078 * g.width;
        let (rise, point) = match self.arch {
            "round" => (0.5 * g.width - rim, 0.),
            _ => (0.8 * g.width, 0.65),
        };
        let shaft = g.top - g.sill - rise - 1.5 * rim;
        let arch = format!(
            "  arcade ThTrim/ThWall 1 {} {} rise={} depth={} rim={} point={point} pier={} stones={} sides=9 trim=ThTrim{glass} at={}\n",
            neat(g.width),
            neat(shaft),
            neat(rise),
            neat(t),
            neat(rim),
            neat(0.12 * g.width),
            self.stones,
            show([a, 0.5 * t, g.sill]),
        );
        [s, arch]
    }
    /// What the stones around a doorway leave free.
    fn outline(&self, g: &Gap) -> Arch {
        let half = 0.5 * g.width;
        if self.arch == "flat" {
            return Arch {
                half,
                spring: g.top,
                rise: 0.,
                point: 0.,
            };
        }
        let rim = 0.078 * g.width;
        let (rise, point) = match self.arch {
            "round" => (half - rim, 0.),
            _ => (0.8 * g.width, 0.65),
        };
        Arch {
            half: half - rim,
            spring: g.top - rise - 1.5 * rim,
            rise,
            point,
        }
    }
    /// The arch needs this height above the lower edge.
    fn needs(&self, width: f64) -> f64 {
        width
            * match self.arch {
                "flat" => 0.2,
                "round" => 0.9,
                _ => 1.3,
            }
    }
}

/// The line that opens a ruin.
pub(super) fn crumble(ruin: f64, seed: u32, lit: bool, site: &Site) -> String {
    let (at, yaw) = (show(site.at.to_array()), neat(site.yaw));
    let lit = if lit { " lit=true" } else { "" };
    format!("crumble {} seed={seed} at={at} yaw={yaw}{lit}", neat(ruin))
}
impl Area {
    pub(super) fn rocks(&mut self) -> Result<()> {
        if self.made.insert("rock materials".into()) {
            for line in MATERIALS.lines() {
                if !self.overrides.contains(head(head(line).1).0) {
                    self.emit(line)?;
                }
            }
        }
        Ok(())
    }
    /// Remember the floor of a hall, cave or canyon.
    fn inhabit(&mut self, site: &Site, [w, d]: [f64; 2]) {
        let floor = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(a, b)| {
            let [x, y] = site.turn(0.5 * a * w, 0.5 * b * d);
            [site.at.x + x, site.at.y + y]
        });
        self.floors.push(floor);
    }
    /// Stand at the entrance unless the script has its own camera. The near
    /// target keeps the second review picture inside the space.
    pub(super) fn stand(
        &mut self,
        site: &Site,
        eye: [f64; 3],
        to: [f64; 3],
        fov: f64,
    ) -> Result<()> {
        if self.camera {
            return Ok(());
        }
        self.camera = true;
        let [a, b] = [eye, to].map(|[x, y, z]| site.point(x, y, z));
        self.emit(&format!("camera {a} {b} fov={fov}"))
    }
    /// Remember the free inside of a space for the check of the scene.
    fn note(&mut self, site: &Site, size: [f64; 3], kind: &'static str) {
        self.frames.push([self.line; 2]);
        let zone = crate::world::Zone {
            group: String::new(),
            name: site.id.clone(),
            at: site.at,
            size: Vec3::from_array(size),
            yaw: site.yaw,
            sides: None,
            line: self.line,
        };
        if !kind.is_empty() {
            self.known.rooms.push((zone.clone(), kind));
        }
        self.spaces.push(zone);
    }
    /// Lamps that are left for all spaces of a scene. The only place that
    /// reads the limit.
    pub(super) fn left_lamps(&self) -> usize {
        HOUSE_LAMPS.saturating_sub(self.lamps)
    }
    /// Several spaces share them.
    pub(super) fn spare_lamps(&self) -> usize {
        // Single halls keep the number they had before pictures took more.
        let all = if self.spots.is_empty() {
            LAMPS
        } else {
            HOUSE_LAMPS
        };
        all.saturating_sub(self.lamps).min(3)
    }
    /// A few lamps along the depth.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lamps(
        &mut self,
        n: usize,
        site: &Site,
        size: [f64; 3],
        z: f64,
        color: &str,
        gain: f64,
        stairs: &[[f64; 4]],
    ) -> Result<()> {
        let first = self.lines;
        self.lamps += n;
        self.lines += n;
        let (color, gain) = self.lamp(color, gain);
        let [w, d, h] = size;
        let step = d / n.max(1) as f64;
        let reach = w.max(step).max(h);
        // The floor below a low lamp must not turn white in a wide room, nor
        // the walls beside one in a tall narrow room.
        let strong = w
            .max(step)
            .max(h.min(2.4 * w).max(0.5 * h))
            .min(3. * z + 6.);
        for (i, [x, y]) in lamp_spots([w, d], n, stairs).into_iter().enumerate() {
            let p = site.point(x, y, z);
            let power = neat(0.42 * gain * strong * strong);
            let size = (0.02 * reach).clamp(0.1, 1.5);
            let range = neat(2.2 * reach);
            self.emit(&if first + i < LINES {
                let size = neat(size);
                format!(
                    "light {{\"at\":[{p}],\"power\":{power},\"radius\":{size},\"range\":{range},\"color\":\"{color}\"}}"
                )
            } else {
                let size = neat(2. * size);
                format!("glow {p} power={power} radius={size} range={range} color={color}")
            })?;
        }
        Ok(())
    }

    /// `ruin=.5` lets everything fall that `make` places. Without it nothing
    /// changes.
    pub(super) fn ruined(
        &mut self,
        w: &mut Words<'_>,
        site: &Site,
        make: impl FnOnce(&mut Self, &mut Words<'_>) -> Result<()>,
    ) -> Result<()> {
        let ruin = w.limited("ruin", 0., 0., 1.)?;
        if ruin <= 0. {
            return make(self, w);
        }
        let seed = w
            .pop("seed")
            .map_or(Ok(self.world_seed), crate::script::compile::to_seed)?;
        let line = crumble(ruin, seed, w.flag("lit")?, site);
        self.emit(&line)?;
        self.falling.clone_from(&line);
        make(self, w)?;
        self.falling.clear();
        if let Some(inside) = self.insides.get_mut(&site.id) {
            inside.ruin = line;
        }
        self.emit("crumble off")
    }
    pub(super) fn hall(&mut self, w: &mut Words<'_>) -> Result<()> {
        let site = Site::parse(&mut w.clone(), "ThHall")?;
        self.ruined(w, &site, Self::whole_hall)
    }
    fn whole_hall(&mut self, w: &mut Words<'_>) -> Result<()> {
        let size = w.point()?;
        let all = within(size, [3., 3., 2.4], [200., 600., 100.])?;
        let [width, depth, height] = all;
        let site = Site::parse(w, "ThHall")?;
        self.inhabit(&site, [width, depth]);
        self.note(&site, all, "");
        let style = w.pop("style").unwrap_or("stone");
        if style != "stone" {
            if w.pop("floor").is_some() {
                return Err(
                    error("floor= needs style=stone, other styles bring their own floor")
                        .detail("option", "floor"),
                );
            }
            return self.styled(w, style, &site, all);
        }
        let columns = w.whole("columns", 0, 40)?;
        let windows = choice(w, "windows", &["tall", "high", "none"])?;
        let arch = choice(w, "arch", &["round", "pointed", "flat"])?;
        let roof = choice(w, "roof", &["beams", "vault", "flat", "open"])?;
        let (doors, hinged) = super::styles::doorways(w)?;
        let lamps = w.whole(
            "lamps",
            if roof == "open" {
                0
            } else {
                self.spare_lamps()
            },
            4,
        )?;
        let glass = w.flag("glass")?;
        let floor = self.floor(w)?;
        self.rocks()?;
        let q = self.quality;
        let id = &site.id;
        let bays = if columns > 0 {
            columns + 1
        } else {
            pick_bays(depth, width, height)
        };
        let bay = depth / bays as f64;
        if bay < 1. {
            return Err(error("use fewer columns, they need a metre between them")
                .detail("option", "columns"));
        }
        let thick = self.thick((0.03 * width).clamp(0.35, 1.4));
        // A vault rests on lower walls. Its crown reaches the full height.
        let rise = if roof == "vault" {
            (0.34 * width).min(0.45 * height)
        } else {
            0.
        };
        let spring = height - rise;
        let half = [0.5 * width, 0.5 * depth];
        let wall = Wall {
            length: bay,
            height: spring,
            thick,
            arch,
            glass,
            stones: q.pick(3, 6, 9),
        };
        let pilaster = (0.05 * bay).clamp(0.08, 0.6);
        let bulge = 0.5 * pilaster.min(0.02 * width);

        // Side walls: one bay, used on both sides.
        let gap = match windows {
            "none" => None,
            kind => {
                let [sill, top] = match kind {
                    "tall" => [(0.16 * spring).clamp(0.9, 2.4), 0.86 * spring],
                    _ => [0.56 * spring, 0.9 * spring],
                };
                let mut width = 0.44 * bay;
                let room = 0.85 * (top - sill);
                if wall.needs(width) > room {
                    width *= room / wall.needs(width);
                }
                (width >= 0.3).then_some(Gap { width, sill, top })
            }
        };
        let [solid, arch] = wall.build(gap);
        let mut s = format!("model {id}Bay colliders=9\n{solid}");
        for x in [[0., pilaster], [bay - pilaster, bay]] {
            s += &block("ThTrim", [x[0], -bulge, 0.], [x[1], 0.02, spring]);
        }
        let band = (0.022 * spring).clamp(0.06, 0.5);
        s += &block(
            "ThTrim",
            [0., -1.4 * bulge, spring - band],
            [bay, 0.02, spring],
        );
        s += &block("ThTrim", [0., -1.3 * bulge, 0.], [bay, 0.02, 1.3 * band]);
        s += "end\n";
        let mut parts = vec!["Bay"];
        if !arch.is_empty() {
            s += &format!("model {id}Window\n{arch}end\n");
            parts.push("Window");
        }
        for part in parts {
            s += &site.row(part, bays, half[0], half[1], -bay, -90.);
            s += &site.row(part, bays, -half[0], -half[1], bay, 90.);
        }

        // Both ends cover the side walls and rise to the ceiling.
        let door = {
            let mut width = (0.2 * width).clamp(1.3, 5.);
            // The end walls rise to the crown of a vault.
            let top = (1.6 * width)
                .min(0.62 * height)
                .max(2.2_f64.min(0.9 * height));
            if wall.needs(width) > 0.7 * top {
                width *= 0.7 * top / wall.needs(width);
            }
            Gap {
                width,
                sill: 0.,
                top,
            }
        };
        let end = Wall {
            length: width + 2. * thick,
            height,
            ..wall
        };
        let mut ends = |name: &str, gap, places: &[f64]| {
            let [solid, arch] = end.build(gap);
            s += &format!("model {id}{name} colliders=5\n{solid}end\n");
            let mut parts = vec![name];
            if !arch.is_empty() {
                s += &format!("model {id}Portal\n{arch}end\n");
                parts.push("Portal");
            }
            for &side in places {
                let x = side * (half[0] + thick);
                let yaw = if side < 0. { 0. } else { 180. };
                for part in &parts {
                    s += &site.put(part, x, -side * half[1], yaw);
                }
            }
        };
        match doors {
            0 => ends("End", None, &[-1., 1.]),
            1 => {
                ends("Door", Some(door), &[1.]);
                ends("End", None, &[-1.]);
            }
            _ => ends("Door", Some(door), &[1., -1.]),
        }

        let mut inside = Floor {
            at: site.at,
            yaw: site.yaw,
            size: all,
            style: self.skin.as_ref().map_or("stone", |s| s.name()).to_owned(),
            shut: true,
            ..Floor::default()
        };
        let half_door = 0.5 * door.width;
        inside.doors.extend((0..doors).map(|i| Door {
            side: 2 * i,
            at: 0.,
            half: half_door,
            outside: false,
        }));
        for i in 0..if hinged { doors } else { 0 } {
            let side = 2. * i as f64 - 1.;
            let [x, y] = site.turn(0., side * half[1]);
            self.gates.push(Gate {
                at: site.at + Vec3::new(x, y, 0.),
                yaw: site.yaw + if i == 0 { 180. } else { 0. },
                arch: wall.outline(&door),
                deep: thick,
                style: inside.style.clone(),
                outside: true,
                room: [String::new(), site.id.clone()],
                line: self.line,
                ruin: self.falling.clone(),
                area: width * depth,
            });
        }
        if let Some(g) = gap {
            inside.windows(bays, bay, 0.5 * g.width, g.sill);
        }
        self.insides.insert(site.id.clone(), inside);

        // One solid floor below the slabs keeps walking simple.
        let paved = q != Quality::Blockout && floor.is_none();
        let deep = 0.12;
        s += &format!(
            "model {id} colliders=1 at={} yaw={}\n",
            site.point(0., 0., 0.),
            neat(site.yaw)
        );
        let top = if paved { -0.015 } else { 0. };
        s += &block(
            floor.as_deref().unwrap_or("ThSlate"),
            [-half[0] - thick, -half[1] - thick, -0.6],
            [half[0] + thick, half[1] + thick, top],
        );
        s += "end\n";
        if paved {
            let stone = (width / 14.).clamp(0.5, 3.);
            let nx = ((width / stone).round() as usize).clamp(2, 20);
            let ny = ((bay / stone).round() as usize).clamp(1, 12);
            s += &format!(
                "model {id}Paving\n  paving ThFloor/ThFloor/ThWall {nx} {ny} {} joint=.012 chip=.012 wear=.25 at={}\nend\n",
                show([width / nx as f64, bay / ny as f64, deep]),
                show([-half[0], 0., 0.])
            );
            s += &site.row("Paving", bays, 0., -half[1], bay, 0.);
        }

        // Columns in two rows on the bay lines.
        let aisle = 0.29 * width;
        if columns > 0 {
            let top = if roof == "vault" {
                spring + rise * (1. - (aisle / half[0]).powi(2)).sqrt()
            } else {
                height
            };
            let r = (0.045 * top)
                .min(0.14 * bay)
                .clamp(0.12, 0.035 * width.max(8.));
            let beam = (1.5 * r).min(0.1 * top);
            let shaft = top - beam;
            let n = q.pick(10, 18, 32);
            let profile = [
                [0.05, 0.],
                [1.45, 0.],
                [1.45, 0.35],
                [1.2, 0.5],
                [1.25, 0.75],
                [1., 1.],
            ]
            .map(|[a, z]| [a * r, z * r]);
            let head = [
                [0.86, 1.6],
                [1., 1.45],
                [0.9, 1.3],
                [1.35, 0.45],
                [1.5, 0.4],
                [1.5, 0.],
                [0.05, 0.],
            ]
            .map(|[a, z]| [a * r, shaft - z * r]);
            let line: Vec<_> = profile
                .iter()
                .chain(&head)
                .map(|[a, z]| format!("{},{}", neat(*a), neat(*z)))
                .collect();
            s += &format!(
                "model {id}Column colliders=1\n  lathe ThTrim 0,0,0 {} sides={n}\nend\n",
                line.join(" ")
            );
            for x in [-aisle, aisle] {
                s += &site.row("Column", columns, x, -half[1] + bay, bay, 0.);
            }
            // The beam joins the columns below the ceiling.
            s += &format!("model {id}Beam colliders=1\n");
            s += &block("ThWall", [-r, 0., shaft], [r, bay, top]);
            s += "end\n";
            for x in [-aisle, aisle] {
                s += &site.row("Beam", bays, x, -half[1], bay, 0.);
            }
        }

        let cover = (0.02 * width).clamp(0.2, 1.);
        let out = half[0] + thick;
        match roof {
            "open" => {}
            "vault" => {
                s += &format!("model {id}Roof colliders=16\n");
                let n = q.pick(8, 14, 20);
                let at = |i: usize, k: f64, y: f64| {
                    let (a, b) = libm::sincos(std::f64::consts::PI * i as f64 / n as f64);
                    show([-(half[0] + k) * b, y, spring + (rise + k) * a])
                };
                for i in 0..n {
                    let ring = |y: f64| {
                        [
                            at(i, 0., y),
                            at(i, thick, y),
                            at(i + 1, thick, y),
                            at(i + 1, 0., y),
                        ]
                        .join("|")
                    };
                    s += &format!("  loft ThWall {} {}\n", ring(0.), ring(bay));
                }
                let r = (0.012 * width).clamp(0.06, 0.5);
                let line: Vec<_> = (0..=n)
                    .map(|i| format!("{},{}", at(i, 0., 0.), neat(r)))
                    .collect();
                // One box around a rib would close the nave.
                s += &format!(
                    "end\nmodel {id}Rib\n  tube ThTrim {} sides=7 steps=2\nend\n",
                    line.join(" ")
                );
                s += &site.row("Roof", bays, 0., -half[1], bay, 0.);
                s += &site.row("Rib", bays, 0., -half[1], bay, 0.);
            }
            kind => {
                s += &format!("model {id}Roof colliders=2\n");
                // A scene may name its own wood.
                let own = |usual, old| {
                    if self.overrides.contains(old) {
                        old
                    } else {
                        usual
                    }
                };
                let mat = if kind == "beams" {
                    own("ThHouseBoard", "ThTimber")
                } else {
                    "ThWall"
                };
                s += &block(mat, [-out, 0., height], [out, bay, height + cover]);
                if kind == "beams" {
                    let b = (0.018 * width).clamp(0.06, 0.5).min(0.03 * height);
                    s += &block(
                        own("ThHouseBeam", "ThBark"),
                        [-half[0], -b, height - 2.4 * b],
                        [half[0], b, height],
                    );
                }
                s += "end\n";
                s += &site.row("Roof", bays, 0., -half[1], bay, 0.);
            }
        }
        self.emit(&s)?;
        self.lamps(lamps, &site, all, 0.62 * height, "ffdcb0", 1., &[])?;
        self.welcome(&site, all)
    }
    /// The view from the entrance of a hall.
    pub(super) fn welcome(&mut self, site: &Site, [width, depth, height]: [f64; 3]) -> Result<()> {
        let y = -0.5 * depth + (0.04 * depth).min(1.5);
        let ahead = (0.45 * depth).min(0.5 * width);
        let level = 1.7_f64.min(0.6 * height);
        self.stand(
            site,
            [0., y, level],
            [0., y + ahead, level + ahead * 0.16],
            72.,
        )
    }

    pub(super) fn cave(&mut self, w: &mut Words<'_>) -> Result<()> {
        let size = w.point()?;
        let all = within(size, [4., 4., 2.5], [300., 300., 120.])?;
        let [width, depth, height] = all;
        let site = Site::parse(w, "ThCave")?;
        self.inhabit(&site, [width, depth]);
        self.note(&site, all, "cave");
        let lamps = w.whole("lamps", self.spare_lamps(), 4)?;
        let mut more = String::new();
        for k in ["mouth", "clear", "passage"] {
            if let Some(v) = w.pop(k) {
                more += &format!(" {k}={}", w.unit.len(v)?);
            }
        }
        for k in ["rough", "openings", "pillars", "drops", "stones"] {
            if let Some(v) = w.pop(k) {
                more += &format!(" {k}={v}");
            }
        }
        let (rock, lamp) = self.strata(w, "ThRock/ThSoil/ThRock", "ffd9ad")?;
        let rock = match self.floor(w)? {
            Some(floor) => {
                let parts: Vec<_> = rock.split('/').collect();
                format!("{}/{floor}/{}", parts[0], parts[parts.len() - 1])
            }
            None => rock,
        };
        let cells = self.quality.pick(3, 8, 14);
        self.emit(&format!(
            "model {} colliders=256 at={} yaw={}
  cavern {rock} {}{more} cells={cells}
end",
            site.id,
            site.point(0., 0., 0.),
            neat(site.yaw),
            show(all)
        ))?;
        let inside = Floor {
            at: site.at,
            yaw: site.yaw,
            size: all,
            style: match &self.skin {
                Some(s) => s.name().to_owned(),
                None if self.mood.is_empty() => "stone".into(),
                None => self.mood.clone(),
            },
            rough: true,
            ..Floor::default()
        };
        self.insides.insert(site.id.clone(), inside);
        self.lamps(lamps, &site, all, 0.55 * height, lamp, 1., &[])?;
        let y = -0.42 * depth;
        let ahead = width.min(0.5 * depth);
        self.stand(
            &site,
            [0., y, 1.7],
            [0., y + ahead, 1.7 + (0.12 * ahead).min(0.3 * height)],
            72.,
        )
    }

    pub(super) fn canyon(&mut self, w: &mut Words<'_>) -> Result<()> {
        let size = w.point()?;
        let all = within(size, [3., 10., 3.], [400., 2000., 400.])?;
        let [width, depth, height] = all;
        let site = Site::parse(w, "ThCanyon")?;
        self.inhabit(&site, [width, depth]);
        self.note(&site, all, "canyon");
        let mut more = String::new();
        if let Some(v) = w.pop("sway") {
            more += &format!(" sway={}", w.unit.len(v)?);
        }
        for k in ["bends", "rough", "slope", "ledges", "stones"] {
            if let Some(v) = w.pop(k) {
                more += &format!(" {k}={v}");
            }
        }
        let (rock, _) = self.strata(w, "ThCliff/ThSand/ThCliff", "")?;
        let cells = self.quality.pick(3, 8, 14);
        self.emit(&format!(
            "model {} colliders=256 at={} yaw={}
  gorge {rock} {}{more} cells={cells}
end",
            site.id,
            site.point(0., 0., 0.),
            neat(site.yaw),
            show(all)
        ))?;
        let y = -0.47 * depth;
        let ahead = (0.5 * width).min(0.2 * depth);
        let up = (0.4 * height / (2. * width)).min(0.35);
        self.stand(&site, [0., y, 1.7], [0., y + ahead, 1.7 + up * ahead], 70.)
    }

    pub(super) fn landscape(&mut self, w: &mut Words<'_>) -> Result<()> {
        let [width, depth] = w.unit.list(w.next("width,depth")?)?;
        if [width, depth].iter().any(|v| !(40.0..=2000.).contains(v)) {
            return Err(error("use a width and depth of 40 to 2000 m"));
        }
        if w.clone().pop("kind").is_some() {
            return self.wilds(w, [width, depth]);
        }
        let small = width.min(depth);
        let relief = w.limited_len("relief", (0.035 * small).min(14.), 0., 60.)?;
        let edge = choice(w, "edge", &["mountains", "hills", "open"])?;
        let tall = w.limited_len(
            "height",
            if edge == "hills" { 0.12 } else { 0.32 } * small,
            1.,
            800.,
        )?;
        let cover = choice(w, "cover", &COVERS)?;
        let density = w.limited("density", 1., 0., 3.)?;
        let clearing = w.limited_len("clearing", (0.12 * small).min(24.), 0., 0.5 * small)?;
        let soil = super::places::soils(w, "summer")?;
        self.rocks()?;
        let q = self.quality;
        // The ground continues below the edge.
        // The forests of these kinds stand in groups below wooded hills.
        let woods = !forest(cover).is_empty();
        let soft = woods && edge == "hills";
        let margin = match edge {
            "open" => 0.,
            _ if soft => 6.,
            _ => 0.25 * tall,
        };
        let [gx, gy] = [width, depth].map(|v| v + 2. * margin);
        let grid = tiles([gx, gy], q);
        let relief = relief.min(grid.tile);
        self.emit(&grid.line(&format!(
            "relief={} plaza={} collision=true{soil}",
            neat(relief),
            neat(clearing)
        )))?;
        let mut hills = String::new();
        if soft {
            self.valley = Some([0.5 * width, 0.5 * depth]);
            hills = self.downs([width, depth, tall], cover, &soil, density)?;
        } else if edge != "open" {
            self.valley = Some([0.5 * width, 0.5 * depth]);
            let rough = if edge == "hills" { 0.25 } else { 0.6 };
            let band = if edge == "hills" { 3. } else { 1.7 } * tall;
            let mat = if edge == "hills" { "ThMoss" } else { "ThMount" };
            self.emit(&format!(
                "model ThEdge at=0,0,0 colliders=256
  ridge {mat} {} rough={rough} band={} sink={} cells={}
end",
                show([width, depth, tall]),
                neat(band),
                neat(0.5 * relief + 0.5),
                q.pick(2, 4, 7)
            ))?;
        }
        let area = width * depth * density;
        // A neighbour goes on behind an open edge.
        let part = if self.joined && edge == "open" {
            0.499
        } else {
            0.45
        };
        let area = area * (part / 0.45) * (part / 0.45);
        let [x, y] = [part * width, part * depth];
        let lane = if woods {
            2.5
        } else {
            (0.03 * width).clamp(2.5, 12.)
        };
        let zone = format!(
            "{} exclude={},{},{},{} snap=true yaw=0,360",
            [-x, -y, x, y].map(|v| neat(v).to_string()).join(","),
            neat(-lane),
            neat(-y - 1.),
            neat(lane),
            neat(y + 1.)
        );
        let amount = |per: f64, max: f64| (area / per).round().min(max) as usize;
        let groves = if woods {
            format!(" groves={}", neat((0.16 * small).clamp(24., 90.).round()))
        } else {
            String::new()
        };
        let trees = amount(if cover == "oak" { 420. } else { 170. }, 15_000.);
        // Hundreds of copies do without the finest twigs.
        let fine = self.quality;
        if fine == Quality::Hero {
            self.quality = Quality::Standard;
        }
        for (name, kind, share) in forest(cover) {
            let Some(kind) = species(kind) else { continue };
            let n = (amount(150., 15_000.) as f64 * share).round();
            if n >= 1. {
                self.plant(name, kind)?;
                self.emit(&format!(
                    "scatter {name} {n} {zone} scale=.7,1.25 spacing=3.4{groves}"
                ))?;
            }
        }
        self.emit(&hills)?;
        if matches!(cover, "fir" | "oak") && trees > 1 {
            self.piece("ThTree", cover, " variants=2")?;
            self.emit(&format!(
                "scatter ThTree {trees} {zone} scale=.6,1.35 spacing={}",
                if cover == "oak" { 6 } else { 3 }
            ))?;
        }
        let rocks = amount(if woods { 1600. } else { 700. }, 3_000.);
        if rocks > 1 {
            self.piece("ThBoulder", "river_rock", " variants=2 colliders=1")?;
            self.emit(&format!(
                "scatter ThBoulder {rocks} {zone} scale=.6,2.6{groves}"
            ))?;
        }
        self.quality = fine;
        let site = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        if self.overview || self.hilly {
            // A building shows itself from outside, a hill too.
            return Ok(());
        }
        let eye = 0.5 * relief + 3.;
        self.stand(
            &site,
            [0., -0.44 * depth, eye],
            [0., -0.24 * depth, eye + 0.01 * depth],
            60.,
        )
    }
}
impl Area {
    /// Hills around the ground of a landscape. Returns the lines of their trees.
    fn downs(
        &mut self,
        [width, depth, tall]: [f64; 3],
        cover: &str,
        soil: &str,
        density: f64,
    ) -> Result<String> {
        let own = seed("ThEdge", self.world_seed);
        let mut hills = Downs {
            size: [width, depth],
            tall,
            reach: 3.2 * tall,
            seed: own,
            foot: vec![],
        };
        let long = hills.around();
        let n = (long / 8.).round().clamp(40., 250.) as usize;
        let edge: Vec<_> = (0..n)
            .map(|i| hills.edge(long * i as f64 / n as f64))
            .collect();
        let points: Vec<_> = edge.iter().map(|e| e.0).collect();
        if let Some(land) = self.land(&|_| false) {
            let all = land.heights(&points)?;
            hills.foot = all.iter().map(|z| (z * 100.).round() / 100.).collect();
        } else {
            hills.foot = vec![0.; n];
        }
        let foot: Vec<_> = hills.foot.iter().map(|z| neat(*z).to_string()).collect();
        let ground = option(soil, "cover=").unwrap_or("meadow");
        // Hidden in the bank stand boxes that nobody walks through.
        let mut text = format!(
            "mat ThFar ground={ground}
model ThEdge at=0,0,0
  downs ThFar {} reach={} seed={own} cells={} rings={} foot={}
end
model ThRim at=0,0,0 colliders=256
",
            show([width, depth, tall]),
            neat(hills.reach),
            self.quality.pick(160, 320, 480),
            self.quality.pick(18, 30, 40),
            foot.join("/")
        );
        let step = long / n as f64;
        for (i, (_, out)) in edge.iter().enumerate() {
            let (p, _) = hills.edge(long * (i as f64 + 0.5) / n as f64);
            let z = 0.5 * (hills.foot[i] + hills.foot[(i + 1) % n]) + 0.6 * BANK;
            let [x, y] = [p[0] + 3.4 * out[0], p[1] + 3.4 * out[1]];
            let wide = [0.5 * step + 0.2, 0.6];
            let [a, b] = if out[0] == 0. {
                wide
            } else {
                [wide[1], wide[0]]
            };
            text += &block("ThFar", [x - a, y - b, z - 5.], [x + a, y + b, z]);
        }
        text += "end\n";
        self.emit(&text)?;
        // Woods on the hills, thinner towards the top.
        let room = long * 0.6 * hills.reach;
        let count = (room / 150. * density).min(1500.) as usize;
        let mut rng = Rng(seed("woods", own));
        let size = (0.16 * width.min(depth)).clamp(24., 90.);
        let list = forest(cover);
        let mut text = String::new();
        for _ in 0..count {
            let (p, out) = hills.edge(long * rng.unit());
            let far = 7. + (0.75 * hills.reach - 7.).max(1.) * rng.unit();
            let slide = rng.between(-1., 1.) * far;
            let p = [
                p[0] + far * out[0] - slide * out[1],
                p[1] + far * out[1] + slide * out[0],
            ];
            let part = rng.unit();
            let mut sum = 0.;
            let kind = list.iter().find(|k| {
                sum += k.2;
                part < sum
            });
            let turn = rng.between(0., 360.).round();
            let scale = rng.between(0.8, 1.3);
            let Some(kind) = kind.filter(|k| wooded(p, size, self.world_seed, k.0, &mut rng))
            else {
                continue;
            };
            let z = hills.height(p[0], p[1]) - 0.15;
            text += &format!(
                "put {} {} yaw={turn} scale={}\n",
                kind.0,
                show([p[0], p[1], z].map(|v| (v * 100.).round() / 100.)),
                (scale * 100.).round() / 100.
            );
        }
        Ok(text)
    }
}
/// The tiles of a wide ground around 0,0.
pub(super) struct Grid {
    pub tile: f64,
    nx: f64,
    ny: f64,
    cells: usize,
}
impl Grid {
    pub fn cell(&self) -> f64 {
        self.tile / self.cells as f64
    }
    /// Width and depth of all tiles.
    pub fn extent(&self) -> [f64; 2] {
        [2. * self.nx * self.tile, 2. * self.ny * self.tile]
    }
    pub fn line(&self, options: &str) -> String {
        let Self { nx, ny, cells, .. } = self;
        format!(
            "ground first={},{} grid={},{} size={} cells={cells} base=2 {options}",
            -nx,
            -ny,
            2. * nx,
            2. * ny,
            neat(self.tile)
        )
    }
}
impl Grid {
    /// The same area with cells of half the size, for shores all over it.
    pub(super) fn finer(mut self, q: Quality) -> Self {
        let tiles = 16. * self.nx * self.ny;
        if tiles <= 64. && self.cell() > 0.6 {
            let cells = (q.pick(9000., 60_000., 150_000_f64) / tiles).sqrt() as usize;
            self.cells = cells.clamp(self.cells.div_ceil(2), 96);
            self.tile *= 0.5;
            self.nx *= 2.;
            self.ny *= 2.;
        }
        self
    }
}
/// Even numbers of square tiles keep the middle at 0,0.
pub(super) fn tiles([gx, gy]: [f64; 2], q: Quality) -> Grid {
    let [mut tile, mut nx, mut ny] = [f64::INFINITY; 3];
    let mut spare = f64::INFINITY;
    for n in 1..=3 {
        let t = gx.min(gy) / (2 * n) as f64;
        let [a, b] = [gx, gy].map(|v| (v / 2. / t - 1e-9).ceil().max(1.));
        let waste = a * b * 4. * t * t / (gx * gy) + 0.02 * f64::from(n - 1);
        if t <= 250. && a * b <= 16. && waste < spare {
            [tile, nx, ny] = [t, a, b];
            spare = waste;
        }
    }
    if !tile.is_finite() {
        // Long strips and very large areas.
        tile = (gx.max(gy) / 16.).max(gx.min(gy) / 2.).min(250.);
        [nx, ny] = [gx, gy].map(|v| (v / 2. / tile - 1e-9).ceil().max(1.));
    }
    let tiles = 4. * nx * ny;
    // Share one budget of cells between the tiles.
    let cells = ((q.pick(9000., 60_000., 150_000.) / 2. / tiles).sqrt() as usize).clamp(8, 96);
    Grid {
        tile,
        nx,
        ny,
        cells,
    }
}
/// Places for `n` lamps along the middle of a room. Beside stairs, given as
/// x0, x1, y0, y1, a lamp moves to the nearest free place. The wall below the
/// steps is as high as the lamp and turns white if it is too close.
pub(super) fn lamp_spots([w, d]: [f64; 2], n: usize, stairs: &[[f64; 4]]) -> Vec<[f64; 2]> {
    let step = d / n.max(1) as f64;
    let find = |at: [f64; 2], away: f64, wall: f64| {
        let free = |[x, y]: [f64; 2]| {
            let hits = |r: &[f64; 4]| {
                x > r[0] - away + 1e-6
                    && x < r[1] + away - 1e-6
                    && y > r[2] - away + 1e-6
                    && y < r[3] + away - 1e-6
            };
            !stairs.iter().any(hits)
        };
        let beside = stairs.iter().flat_map(|r| {
            [
                [r[0] - away, at[1]],
                [r[1] + away, at[1]],
                [at[0], r[2] - away],
                [at[0], r[3] + away],
            ]
        });
        let far = |p: &[f64; 2]| (p[0] - at[0]).hypot(p[1] - at[1]);
        let inside = |p: &[f64; 2]| p[0].abs() < 0.5 * w - wall && p[1].abs() < 0.5 * d - wall;
        std::iter::once(at)
            .chain(beside)
            .filter(|p| inside(p) && free(*p))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let one = |i: usize| {
        let at = [0., -0.5 * d + (i as f64 + 0.5) * step];
        // Not towards another wall either, nor into the rows of columns.
        let wide = [0.25, 0.2, 0.15].into_iter().find_map(|part| {
            let away = (part * w).clamp(0.5, 2.);
            find(at, away, away).filter(|p| p[0].abs() < 0.25 * w)
        });
        wide.or_else(|| find(at, (0.1 * w).clamp(0.5, 1.1), 0.5))
            .unwrap_or(at)
    };
    (0..n).map(one).collect()
}
pub(super) fn pick_bays(depth: f64, width: f64, height: f64) -> usize {
    let size = (0.3 * width.min(1.6 * height)).clamp(2., 9.);
    ((depth / size).round() as usize).clamp(1, 60)
}

#[cfg(test)]
mod tests {
    use super::lamp_spots;

    #[test]
    fn a_lamp_leaves_the_wall_of_stairs_dark_enough() {
        // Cellars with stairs along one wall that end just before the middle.
        for ([w, d], lane) in [
            ([8., 8.], [-4., 2.1, -4., -0.85]),
            ([7., 7.], [-3.5, 1.8, -3.5, -0.7]),
            ([10., 12.], [-5., -0.9, -3., 3.]),
        ] {
            for [x, y] in lamp_spots([w, d], 1, &[lane]) {
                let beside = |v: f64, a: f64, b: f64| (a - v).max(v - b).max(0.);
                let gap = beside(x, lane[0], lane[1]).hypot(beside(y, lane[2], lane[3]));
                assert!(gap > 1.7, "{w} x {d}: {gap}");
                let wall = (0.5 * w - x.abs()).min(0.5 * d - y.abs());
                assert!(wall > 1.7, "{w} x {d}: {wall} to the wall");
            }
        }
        // Without stairs, or far from them, the row stays in the middle.
        let row = [[0., -5.], [0., 0.], [0., 5.]];
        assert_eq!(lamp_spots([14., 15.], 3, &[]), row);
        assert_eq!(lamp_spots([14., 15.], 3, &[[-7., -5., -7., 7.]]), row);
        // Where nothing is far enough away, the nearest free place remains.
        let tight = lamp_spots([4., 4.], 1, &[[-2., 2., -2., 0.9]]);
        assert_eq!(tight, [[0., 1.4]]);
    }
}
