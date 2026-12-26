//! `landscape 300,300 kind=desert`: desert, swamp, coast and volcano. The
//! ground is one function (`generate/land.rs`), what grows and lies on it is
//! one table per kind.
use super::super::compile::land::word;
use super::spaces::{Site, choice, neat, show};
use super::*;
use crate::generate::land::{KINDS, Kind, Land, MARSH};
use crate::script::words::seed;
use serde_json::json;
use theo_geom::Vec3;

/// One kind of thing on a landscape. A further plant is one more entry.
struct Sown {
    name: &'static str,
    /// Lines that define it. `<4|8|16>` gives a number for each quality.
    model: &'static str,
    /// Square metres for one of them, and the most in any scene.
    per: f64,
    most: f64,
    /// Options of the scatter line: `where=`, `scale=`, `spacing=`.
    how: &'static str,
}

const DESERT: &[Sown] = &[
    Sown {
        name: "ThButte",
        model: "model ThButte variants=<1|3|3> colliders=6
  strata ThSandRock/ThSandSoft/ThSandDark 17,12,8 beds=<5|9|12> sides=<14|30|44> lean=.3 dip=5
  strata ThSandRock/ThSandSoft/ThSandDark 8,7,3.4 beds=<3|5|6> sides=<12|20|30> lean=.4 dip=7 at=8,-5,0
  spray ThSandRock/ThSandSoft <12|46|90> 11,9,.05 .5,.4,.3 tilt=30 sides=7
end",
        per: 13_000.,
        most: 40.,
        how: "where=patch scale=.55,1.5 spacing=34",
    },
    Sown {
        name: "ThLedge",
        model: "model ThLedge variants=<1|2|3> colliders=3
  strata ThSandRock/ThSandSoft/ThSandDark 3.6,2.5,1.25 beds=<3|5|6> sides=<10|20|28> lean=.38 dip=8
  spray ThSandRock/ThSandSoft <4|16|30> 2.6,2,.03 .19,.15,.1 tilt=30 sides=6
end",
        per: 900.,
        most: 500.,
        how: "where=patch scale=.45,1.6 spacing=5",
    },
    Sown {
        name: "ThScree",
        model: "model ThScree variants=3
  spray ThSandRock/ThSandDark/ThSandSoft <10|26|44> 1.5,1.2,.012 .1,.08,.05 tilt=24 sides=6
end",
        per: 110.,
        most: 1_900.,
        how: "where=patch scale=.6,1.7",
    },
    Sown {
        name: "ThDryShrub",
        model: "model ThDryShrub variants=<2|3|4>
  shrub ThDryWood/ThSage .85 stems=<7|13|24> leaves=<0|3|4> spread=.95
end",
        per: 200.,
        most: 1_500.,
        how: "where=flat scale=.45,1.35",
    },
    Sown {
        name: "ThDryGrass",
        model: "mat ThHay c4a86a detail=foliage frequency=5 rough=.85 bump=.06 contrast=.25
model ThDryGrass variants=<2|3|3>
  reeds ThHay/ThHay/ThDryWood <10|22|34> .42 spread=.12
end",
        per: 70.,
        most: 3_000.,
        how: "where=flat scale=.5,1.4",
    },
    Sown {
        name: "ThDeadTree",
        model: "model ThDeadTree variants=<1|2|3>
  snag ThBleached 5.2 limbs=<5|7|9> levels=<2|3|3> crooked=.8 flare=1.5 firm=true
end",
        per: 9_000.,
        most: 60.,
        how: "where=flat scale=.6,1.25 spacing=14",
    },
];
const SWAMP: &[Sown] = &[
    Sown {
        name: "ThCypress",
        model: "model ThCypress variants=<1|3|3>
  snag ThBogWood 13 limbs=<6|7|9> levels=<2|3|3> thick=.36 crooked=.45 flare=2.6 roots=9 beard=ThBeard lean=3 firm=true
end",
        per: 420.,
        most: 900.,
        how: "where=shallow scale=.6,1.25 spacing=3.6",
    },
    Sown {
        name: "ThDeadTree",
        model: "model ThDeadTree variants=<1|2|3>
  snag ThBogWood 7 limbs=<4|6|8> levels=<2|2|3> thick=.2 crooked=.75 flare=1.9 roots=6 beard=ThBeard lean=11 firm=true
end",
        per: 620.,
        most: 450.,
        how: "where=any scale=.45,1.2 spacing=2.5",
    },
    Sown {
        name: "ThLog",
        model: "model ThLog variants=<1|2|3> colliders=2
  driftwood ThBogWood 5.4 thick=.24
end",
        per: 900.,
        most: 300.,
        how: "where=shallow scale=.5,1.2",
    },
    Sown {
        name: "ThSedge",
        model: "mat ThSedgeLeaf 5f6a34 detail=foliage frequency=5 rough=.7 bump=.07 contrast=.3
mat ThSedgeDry 8d7a45 detail=foliage frequency=5 rough=.8 bump=.07 contrast=.3
model ThSedge variants=<2|3|4>
  reeds ThSedgeLeaf/ThSedgeLeaf/ThSedgeDry <10|26|40> 1.5 spread=.42 head=ThBogWood
end",
        per: 90.,
        most: 2_400.,
        how: "where=shore scale=.5,1.3",
    },
    Sown {
        name: "ThTussock",
        model: "model ThTussock variants=<2|3|3>
  reeds ThSedgeLeaf/ThSedgeLeaf/ThSedgeDry <12|30|46> .62 spread=.24
end",
        per: 90.,
        most: 2_400.,
        how: "where=dry scale=.5,1.35",
    },
    Sown {
        name: "ThPads",
        model: "mat ThPad 4d6330 detail=foliage frequency=2 rough=.45 bump=.05 contrast=.3
model ThPads variants=3
  spray ThPad <8|16|24> .95,.8,.0015 .15,.14,.004 tilt=1.5 sides=9
end",
        per: 140.,
        most: 1_100.,
        how: "where=water",
    },
    Sown {
        name: "ThBogShrub",
        model: "mat ThBogLeaf 4c5a2c detail=foliage frequency=6 rough=.6 bump=.06 contrast=.3
model ThBogShrub variants=<1|2|3>
  shrub ThBogWood/ThBogLeaf 1.7 stems=<8|14|28> leaves=<3|4|6> spread=.7
end",
        per: 700.,
        most: 380.,
        how: "where=dry scale=.5,1.2",
    },
];
const COAST: &[Sown] = &[
    Sown {
        name: "ThDriftwood",
        model: "model ThDriftwood variants=<2|4|6> colliders=2
  driftwood ThDrift/ThDriftBark 3.4
end",
        per: 3_400.,
        most: 260.,
        how: "where=strand scale=.4,1.25",
    },
    Sown {
        name: "ThMarram",
        model: "mat ThMarramLeaf 8d955a detail=foliage frequency=5 rough=.75 bump=.06 contrast=.25
mat ThMarramDry bda671 detail=foliage frequency=5 rough=.8 bump=.06 contrast=.25
model ThMarram variants=<2|3|4>
  reeds ThMarramLeaf/ThMarramLeaf/ThMarramDry <12|34|52> .8 spread=.2
end",
        per: 24.,
        most: 5_500.,
        how: "where=patch scale=.45,1.3",
    },
    Sown {
        name: "ThCoastShrub",
        model: "asset ThCoastShrub bush height=1.3 variants=<1|1|2> detail=<.3|.6|1>",
        per: 300.,
        most: 900.,
        how: "where=thicket scale=.6,1.8",
    },
    Sown {
        name: "ThCoastGrass",
        model: "mat ThTallLeaf 7f8d4c detail=foliage frequency=5 rough=.75 bump=.06 contrast=.25
model ThCoastGrass
  reeds ThTallLeaf/ThTallLeaf/ThTallLeaf <14|34|52> 1.05 spread=.22
end",
        per: 140.,
        most: 1_800.,
        how: "where=thicket scale=.6,1.3",
    },
    // The wind from the sea has bent them inland.
    Sown {
        name: "ThWindTree",
        model: "asset ThWindTree oak_tree form=windswept height=5 variants=<1|2|2> detail=<.3|.7|1>",
        per: 3_200.,
        most: 130.,
        how: "where=lee scale=.6,1.35 spacing=3.5 yaw=-30,30",
    },
];
const VOLCANO: &[Sown] = &[
    Sown {
        name: "ThColumns",
        model: "model ThColumns variants=<1|3|3> colliders=5
  columns ThBasalt/ThBasaltDark 3.4,2.5,4.2 thick=.34 lean=4
end",
        per: 9_000.,
        most: 60.,
        how: "where=patch scale=.6,1.7 spacing=14",
    },
    Sown {
        name: "ThLavaRock",
        model: "model ThLavaRock variants=<1|3|4> colliders=1
  strata ThBasalt/ThBasaltDark/ThSlag 2.3,1.8,1.5 beds=<2|3|4> sides=<9|16|24> lean=.5 rough=.8 dip=9
end",
        per: 420.,
        most: 1_300.,
        how: "where=any scale=.3,1.7 spacing=2",
    },
    Sown {
        name: "ThCinders",
        model: "model ThCinders variants=3
  spray ThBasalt/ThSlag/ThBasaltDark <10|28|46> 1.6,1.3,.015 .11,.09,.07 tilt=60 sides=6
end",
        per: 75.,
        most: 3_200.,
        how: "where=flat scale=.5,1.9",
    },
    Sown {
        name: "ThBurntTree",
        model: "model ThBurntTree variants=<1|2|3>
  snag ThChar 5.4 limbs=<3|5|7> levels=<2|2|3> crooked=.6 flare=1.4 lean=8 firm=true
end",
        per: 1_900.,
        most: 260.,
        how: "where=flat scale=.5,1.25 spacing=5",
    },
];

const MATERIALS: [&str; 4] = [
    "mat ThSandRock b98a5c detail=stone frequency=1.1 contrast=.4 bump=.3 rough=.92 smooth=26
mat ThSandSoft cfa777 detail=stone frequency=1.6 contrast=.35 bump=.24 rough=.95 smooth=26
mat ThSandDark 96643f detail=stone frequency=1.3 contrast=.42 bump=.3 rough=.92 smooth=26
mat ThDryWood 8b7558 detail=wood rough=.9
mat ThSage 8f9468 detail=foliage frequency=6 rough=.8 bump=.05 contrast=.25
mat ThBleached b3a48c detail=wood rough=.88 age=.25",
    "mat ThBogWood 57493a detail=bark rough=.86 moss=.3 smooth=60
mat ThBeard 7f8468 detail=foliage frequency=4 rough=.9 bump=.08 contrast=.35",
    "mat ThDrift b4aa98 detail=wood rough=.86 age=.2 smooth=50
mat ThDriftBark 8a7863 detail=bark rough=.95 bump=.3
mat ThDryWood 7a6a52 detail=wood rough=.9
mat ThCrag 9a9282 detail=stone frequency=.9 contrast=.45 bump=.3 rough=.9 smooth=26
mat ThCragDark 6f6a60 detail=stone frequency=1.1 contrast=.5 bump=.3 rough=.9 smooth=26",
    "mat ThBasalt 45413f detail=stone frequency=1.6 contrast=.45 bump=.24 rough=.82 smooth=26
mat ThBasaltDark 2b2827 detail=stone frequency=1.9 contrast=.5 bump=.26 rough=.8 smooth=26
mat ThSlag 6b4034 detail=stone frequency=2.4 contrast=.5 bump=.34 rough=.94 smooth=26
mat ThChar 2f2a27 detail=bark rough=.95",
];

/// Thickness of the water of a swamp, a little below the deepest ground.
const SHEET: f64 = 1.43;

/// `<4|8|16>` in lines of the tables.
fn pick(text: &str, q: Quality) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((a, b)) = rest.split_once('<') {
        let (list, after) = b.split_once('>').unwrap_or((b, ""));
        let v: Vec<_> = list.split('|').collect();
        out += a;
        out += q.pick(v[0], v[1], v[2]);
        rest = after;
    }
    out + rest
}

/// Cut the still water of a swamp out of everything below the ground. The
/// buildings are known at the end. Ground covers the edges, two centimetres
/// outside of the walls.
pub(super) fn drain(source: &mut Source<'_>) -> Result<()> {
    let sheet = |l: &str| l.trim_start().starts_with("box ThMarshWater ");
    let mut lines: Vec<_> = source.text.lines().collect();
    let Some(i) = lines.iter().position(|l| sheet(l)) else {
        return Ok(());
    };
    // An unpacked script has the holes already.
    if lines.get(i + 1).is_none_or(|l| head(l).0 == "cut") {
        return Ok(());
    }
    let cuts: Vec<_> = super::super::compile::plot::find(source)?
        .pits()
        .map(|p| {
            let [w, d] = p.size.map(|v| neat(v + 0.04));
            let mid = show([p.mid[0], p.mid[1], MARSH - 0.5 * SHEET]);
            format!(
                "  cut {mid} {w},{d},{} angle=0,0,{}",
                SHEET + 0.2,
                neat(p.yaw)
            )
        })
        .collect();
    if cuts.is_empty() {
        return Ok(());
    }
    lines.splice(i + 1..i + 1, cuts.iter().map(String::as_str));
    let text = lines.join("\n") + "\n";
    let line = source.line(i) as u32;
    source
        .origins
        .splice(i + 1..i + 1, cuts.iter().map(|_| line));
    source.text = text.into();
    Ok(())
}

impl Area {
    pub(super) fn wilds(&mut self, w: &mut Words<'_>, [width, depth]: [f64; 2]) -> Result<()> {
        use super::super::compile::ground::one_of;
        let name = one_of("kind", w.pop("kind").unwrap_or("desert"), &KINDS)?;
        let kind: Kind = serde_json::from_value(json!(name))
            .map_err(|_| error("use kind=desert, swamp, coast or volcano"))?;
        let small = width.min(depth);
        let mut land = Land {
            kind,
            size: [width, depth],
            tall: 0.,
            clear: 0.,
            seed: match w.pop("seed") {
                Some(s) => super::super::compile::to_seed(s)?,
                None => seed("Landscape", self.world_seed) & 0xffff,
            },
            shore: [0.; 3],
        };
        let tall = match kind {
            Kind::Desert => 0.13 * land.wave(),
            Kind::Swamp => 0.7,
            Kind::Coast => (0.045 * small).clamp(5., 40.),
            Kind::Volcano => 0.135 * small,
        };
        let most = if kind == Kind::Swamp { 6. } else { 600. };
        land.tall = neat(w.limited_len("height", tall, 0., most)?);
        let clear = match kind {
            Kind::Swamp => (0.06 * small).min(12.),
            _ => (0.1 * small).min(24.),
        };
        land.clear = neat(w.limited_len("clearing", clear, 0., 0.4 * small)?);
        let density = w.limited("density", 1., 0., 3.)?;
        if kind == Kind::Coast {
            let share = match choice(w, "shore", &["mixed", "beach", "cliffs"])? {
                "beach" => 0.,
                "cliffs" => 1.,
                _ => 0.42,
            };
            let beach = w.limited_len("beach", (0.045 * small).clamp(6., 24.), 3., 80.)?;
            // Room for a house on the smallest coast.
            let sea = (0.14 * depth).max((0.27 * depth).min(17.));
            land.shore = [neat(sea), neat(beach), share];
        }
        let oasis = kind == Kind::Desert && w.flag("oasis")?;
        let edge = choice(w, "edge", &["open", "mountains", "hills"])?;
        if edge != "open" && kind == Kind::Coast {
            return Err(
                error("a coast is open to the sea, leave edge= out").detail("option", "edge")
            );
        }
        let usual = ["dunes", "swamp", "coast", "ash"][kind as usize];
        let soil = super::places::soils_of(w, "summer", Some(usual))?;
        self.rocks()?;
        self.emit(MATERIALS[kind as usize])?;
        let q = self.quality;
        let margin = if edge == "open" { 0. } else { 0.06 * small };
        let [gx, gy] = [width, depth].map(|v| v + 2. * margin);
        let mut grid = super::spaces::tiles([gx, gy], q);
        if kind == Kind::Swamp {
            grid = grid.finer(q);
        }
        let extent = grid.extent();
        self.emit(&grid.line(&format!(
            "relief=1 plaza={} collision=true land={}{soil}",
            neat(land.clear),
            word(&land)
        )))?;
        if edge == "open" {
            let reach = (1.6 * small).clamp(160., 1200.);
            let cover = soil.trim_start().trim_start_matches("cover=");
            let cover = match cover.split(' ').next() {
                // Seen from far, grass hides the sand below it.
                Some("coast") | None => "meadow",
                Some(cover) => cover,
            };
            self.emit(&format!(
                "mat ThFar ground={cover}
model ThBeyond at=0,0,0
  apron ThFar {},{} land={} reach={} cell={} cells={} rings={}
end",
                neat(extent[0]),
                neat(extent[1]),
                word(&land),
                neat(reach),
                neat(grid.cell()),
                q.pick(96, 200, 340),
                q.pick(18, 36, 54)
            ))?;
            if let Some(level) = land.level() {
                self.marsh(extent.map(|v| v + 2. * reach), level)?;
            }
        } else {
            self.valley = Some([0.5 * width, 0.5 * depth]);
            let hills = edge == "hills";
            let high = if hills { 0.12 } else { 0.3 } * small;
            let mat = match kind {
                Kind::Desert => "ThSandRock",
                Kind::Volcano => "ThBasalt",
                _ if hills => "ThMoss",
                _ => "ThMount",
            };
            self.emit(&format!(
                "model ThEdge at=0,0,0 colliders=256
  ridge {mat} {} rough={} band={} sink={} cells={}
end",
                show([width, depth, high]),
                if hills { 0.25 } else { 0.6 },
                neat(if hills { 3. } else { 1.7 } * high),
                neat(0.5 * land.tall.min(0.1 * small) + 1.5),
                q.pick(2, 4, 7)
            ))?;
            if let Some(level) = land.level() {
                self.marsh(extent, level)?;
            }
        }
        // Hundreds of copies do without the finest twigs.
        if q == Quality::Hero && width * depth > 40_000. {
            self.quality = Quality::Standard;
        }
        let table = [DESERT, SWAMP, COAST, VOLCANO][kind as usize];
        self.sow(table, &land, density)?;
        self.quality = q;
        self.climate(name)?;
        if oasis {
            self.oasis(&land)?;
        }
        match kind {
            Kind::Coast => {
                self.cliffs(&land, grid.cell())?;
                self.surf(&land);
            }
            Kind::Volcano => self.streams(&land, grid.cell())?,
            _ => {}
        }
        self.outlook(&land, grid.cell())
    }

    /// Everything of a table, but nothing on the lane along Y.
    fn sow(&mut self, table: &[Sown], land: &Land, density: f64) -> Result<()> {
        let [x, y] = land.size.map(|v| 0.485 * v);
        let lane = (0.012 * land.size[0]).clamp(1.8, 5.);
        for s in table.iter().filter(|s| s.per > 0.) {
            let n = (land.size[0] * land.size[1] / s.per * density).round();
            let n = n.min(s.most * density.max(1.)) as usize;
            if n == 0 {
                continue;
            }
            let mut model = pick(s.model, self.quality);
            for k in n + 1..=6 {
                model = model.replace(&format!("variants={k}"), &format!("variants={n}"));
            }
            self.emit(&model)?;
            self.named.insert(s.name.into());
            // A butte is as wide as a house, all of it stays off the lane.
            let lane = if s.name == "ThButte" {
                lane + 14.
            } else {
                lane
            };
            // Of a swamp the lane itself winds, on dry ground.
            let free = if land.kind == Kind::Swamp && s.how.contains("where=shallow") {
                String::new()
            } else {
                let [a, b] = [-lane, lane].map(neat);
                format!(" exclude={a},{},{b},{}", neat(-y - 1.), neat(y + 1.))
            };
            let turn = if s.how.contains("yaw=") {
                ""
            } else {
                " yaw=0,360"
            };
            self.emit(&format!(
                "scatter {} {n} {},{},{},{} {} snap=true{turn}{free}",
                s.name,
                neat(-x),
                neat(-y),
                neat(x),
                neat(y),
                s.how
            ))?;
        }
        Ok(())
    }

    /// The still dark water of a swamp, one sheet below everything. It ends a
    /// little below the deepest ground, above the rooms of a dungeon.
    fn marsh(&mut self, [w, d]: [f64; 2], level: f64) -> Result<()> {
        let water = json!({"color":"cfd6c8","roughness":0.04,"smooth":70,
            "detail":{"pattern":"current","scale":0.9,"bump":0.012,"contrast":0.05,"variation":0.02,
                "flow":{"velocity":[0.03,0.015,0.],"foam":0.,"color":"8c8a70","streaks":0.,"shore":0.,"live":true}},
            "transmission":{"ior":1.333,"amount":0.92,"attenuation":"5a4f2e","distance":0.42,
                "thickness":0.7,"scatter":"17190f"}});
        self.emit(&format!(
            "material ThMarshWater {water}
model ThMarsh at=0,0,0
  box ThMarshWater 0,0,{} {},{},{SHEET}
end",
            neat(level - 0.5 * SHEET),
            neat(w),
            neat(d)
        ))
    }

    /// Light and sky that fit, unless the script sets its own.
    fn climate(&mut self, name: &str) -> Result<()> {
        if self.lit {
            return Ok(());
        }
        let name = match name {
            "desert" => "desert_sun",
            "swamp" => "swamp_mist",
            "coast" => "sea_breeze",
            _ => "ash_glow",
        };
        // The camera of this landscape follows later.
        let camera = std::mem::replace(&mut self.camera, true);
        let mut w = Words::parse(name, Unit::Metre)?;
        let done = self.lighting(&mut w);
        self.camera = camera;
        done
    }

    /// A pool with green shrubs and reeds at the edge of the level ground.
    fn oasis(&mut self, land: &Land) -> Result<()> {
        let r = land.clear.max(9.);
        let [x, y] = [0.42 * r, 0.25 * r].map(neat);
        let size = [0.95 * r, 0.7 * r].map(neat);
        self.wet(&format!(
            "lake {},{} id=Oasis at={x},{y} yaw=20 shore=sand reeds=2 stones=.4 water=turquoise",
            size[0], size[1]
        ));
        self.emit("mat ThLush 5d7a34 detail=foliage frequency=6 rough=.6 bump=.06 contrast=.3")?;
        self.emit(&pick(
            "model ThLushShrub variants=<1|2|3>
  shrub ThDryWood/ThLush 1.8 stems=<9|24|36> leaves=<3|5|7> spread=.75
end
model ThLushGrass variants=<2|3|3>
  reeds ThLush/ThLush/ThHay <12|30|46> .55 spread=.2
end",
            self.quality,
        ))?;
        let [a, b, c, d] = [x - 1.2 * r, y - r, x + 1.2 * r, y + r].map(neat);
        let n = |per: f64| (r * r / per).round().clamp(4., 400.);
        self.emit(&format!(
            "scatter ThLushShrub {} {a},{b},{c},{d} scale=.5,1.3 spacing=1.6 snap=true
scatter ThLushGrass {} {a},{b},{c},{d} scale=.5,1.4 snap=true",
            n(14.),
            n(1.6)
        ))
    }

    /// Rock with real edges before the steep ground of the cliffs, and what
    /// fell from it.
    fn cliffs(&mut self, land: &Land, cell: f64) -> Result<()> {
        let q = self.quality;
        let [width, _] = land.size;
        let high = land.tall;
        let face = land.face(cell);
        let step = (0.55 * high).clamp(5., 14.);
        let n = (width / step) as i32;
        let mut lines = String::new();
        let mut rng = crate::script::words::Rng(land.seed ^ 0x3c1f);
        for i in 0..n {
            let x = -0.5 * width + (f64::from(i) + 0.5 + rng.between(-0.3, 0.3)) * step;
            let share = land.crag(x);
            let turn = rng.between(-25., 25.);
            let size = rng.between(0.85, 1.15);
            if share < 0.35 {
                continue;
            }
            let y = land.shore[0] + land.bay(x) - land.foot(x);
            // Buttresses lean on the slope. Behind and between them stands a
            // row whose top reaches the grass on the edge.
            let back = 0.13 * high + 0.05 * step;
            let edge = |x: f64| {
                let y = land.shore[0] + land.bay(x) - land.foot(x) - face;
                (y, land.height(x, y - 1., cell))
            };
            let mut stand = |x: f64, y: f64, top: f64| {
                // No teeth where a hollow meets the beach.
                if top < 0.3 * high {
                    return;
                }
                let size = (top + 0.6) / (0.93 * high);
                lines += &format!(
                    "put ThCliffFace {} yaw={} scale={}\n",
                    show([x, y, -0.6]),
                    neat(turn),
                    neat(size.min(1.6))
                );
            };
            stand(x, y - back, edge(x).1 * (size - 0.18));
            let side = 0.5 * width - 0.5 * step;
            let between = (x + 0.5 * step).min(side);
            if land.crag(between) > 0.2 {
                let (y, top) = edge(between);
                stand(between, y - 0.1 * high, top + 2. * (size - 1.));
            }
            for _ in 0..2 {
                let away = rng.between(-0.6, 3.6);
                // None lies beyond the edge of the ground.
                let side = 0.5 * width - 1.;
                let x = (x + rng.between(-0.5, 0.5) * step).clamp(-side, side);
                lines += &format!(
                    "put ThCliffRock {} yaw={} scale={} snap=true\n",
                    show([x, y + away, 0.]),
                    rng.between(0., 360.).round(),
                    neat(rng.between(0.4, 1.3) * (1.1 - 0.15 * away))
                );
            }
        }
        if lines.is_empty() {
            return Ok(());
        }
        let count = lines.matches("ThCliffFace").count();
        self.emit(&format!(
            "model ThCliffFace variants={} colliders=6
  strata ThCrag/ThCragDark/ThCrag {} beds={} sides={} lean=.3 rough=.8 dip=4
end
model ThCliffRock variants={} colliders=1
  strata ThCrag/ThCragDark 1.7,1.3,1.05 beds=3 sides={} lean=.45 rough=.8 dip=12
end",
            count.min(q.pick(1, 3, 4)),
            show([1.5 * step, 0.62 * high, 0.93 * high]),
            q.pick(6, 11, 14),
            q.pick(14, 32, 44),
            (2 * count).min(3),
            q.pick(9, 16, 22)
        ))?;
        self.emit(&lines)
    }
    /// The sea reaches to the horizon and past both ends of the land.
    fn surf(&mut self, land: &Land) {
        let [width, depth] = land.size;
        let [shore, beach, _] = land.shore;
        let wide = (4. * width).clamp(600., 2000.);
        let far = (4. * depth).clamp(600., 2000.);
        self.wet(&format!(
            "sea {},{} id=Sea at=0,{shore} beach={beach} shore=beach rough=.5 even=true seed={}",
            neat(wide),
            neat(far),
            land.seed
        ));
    }
    /// A lake in the crater and streams from its rim down to the plain.
    fn streams(&mut self, land: &Land, cell: f64) -> Result<()> {
        let ([x, y], _) = land.vent();
        let (rim, floor) = land.crater();
        let list = |v: Vec<f64>| v.iter().map(f64::to_string).collect::<Vec<_>>().join(",");
        self.wet(&format!(
            "lake {0},{0} id=Crater at={x},{1},{2} water=lava depth=1 bank=2 stones=.2 seed={3}",
            neat(1.05 * rim),
            neat(y),
            neat(floor + 0.3),
            land.seed
        ));
        let count = if land.small() < 150. { 2 } else { 4 };
        // On the steep cone the cells of the ground are coarse for a bend. A
        // deep bed keeps them below the lava, and nobody sees it.
        let deep = neat((0.0064 * land.small()).clamp(1.5, 10.));
        for (i, way) in land.streams(count).iter().enumerate() {
            let points: Vec<_> = way.iter().map(|p| show(*p)).collect();
            // Lava only runs down, through small rises as well.
            let mut low = f64::INFINITY;
            let grade = way.iter().map(|p| {
                low = low.min(land.height(p[0], p[1], cell)) - 0.02;
                neat(low)
            });
            self.wet(&format!(
                "river stream id=Lava{} course={} grade={} water=lava depth={deep} speed=.4 rough=1 stones=1 seed={}",
                i + 1,
                points.join("|"),
                list(grade.collect()),
                land.seed + i as u32
            ));
            // Its glow on the banks.
            let n = self.quality.pick(2, 4, 6);
            for k in 0..n {
                let [x, y, wide] = way[way.len() - 2 - k * (way.len() - 4) / n];
                self.glow([x, y], land.height(x, y, cell) + 0.35 * wide, wide)?;
            }
        }
        self.glow([x, y], floor + 0.5 * rim, 0.7 * rim)?;
        let high = 1.5 * land.tall + 2. * rim;
        // In a game a soft shader takes over from the solid heaps.
        let smoke = json!({"color":"53474a","roughness":1,"smooth":120,"emission":[0.002,0.002,0.002],
            "detail":{"pattern":"current","scale":1. / high,"bump":0,"contrast":0,"variation":0,
                "flow":{"velocity":[0.02,0.,0.05],"foam":0.,"color":"53474a","streaks":0.,"shore":0.,"live":true}}});
        let heaps = self.quality.pick(36, 100, 160);
        self.emit(&format!(
            "material ThSmoke {smoke}
model ThPlume at={},{},{}
  plume ThSmoke {},{},1 lean=.55 heaps={heaps}
end",
            neat(x),
            neat(y),
            neat(floor + 0.2 * rim),
            neat(0.62 * rim),
            neat(high)
        ))
    }
    /// A light above lava of this width.
    fn glow(&mut self, [x, y]: [f64; 2], z: f64, wide: f64) -> Result<()> {
        self.emit(&format!(
            "light at={} power={} range={} color=ff6a22 radius={} flicker=.12",
            show([x, y, z]),
            neat(1.1 * wide * wide),
            neat(2.6 * wide),
            neat(0.2 * wide)
        ))
    }

    /// A water of the landscape itself, written like a line of the script.
    fn wet(&mut self, line: &str) {
        let (cmd, tail) = head(line);
        let later = self.own_water(cmd, tail);
        self.lakes.push(later);
    }

    /// The camera at eye height on the lane.
    fn outlook(&mut self, land: &Land, cell: f64) -> Result<()> {
        if self.overview || self.hilly {
            return Ok(());
        }
        let [width, depth] = land.size;
        let eye = |x: f64, y: f64| {
            let ground = land.height(x, y, cell);
            let floor = land.level().map_or(ground, |l| ground.max(l + 0.2));
            [x, y, floor + 1.7]
        };
        let (from, to) = match land.kind {
            Kind::Swamp => {
                let y = -0.3 * depth;
                let ahead = y + 14.;
                (eye(land.trail(y), y), eye(land.trail(ahead), ahead))
            }
            Kind::Coast => {
                let [shore, beach, _] = land.shore;
                let x = 0.1 * width.min(400.);
                let mut y = shore - 1.15 * beach;
                // On a small beach that would be inside the rock.
                if land.crag(x) > 0.2 {
                    let inland = land.foot(x) - 0.2 * land.tall - 2.;
                    y = y.max(shore + land.bay(x) - inland.max(1.));
                }
                let from = eye(x, y);
                (from, [from[0] - 30., y + 9., from[2] + 0.9])
            }
            Kind::Volcano => {
                // Beside the end of the first stream, with the cone behind it.
                let ([mx, my], _) = land.vent();
                let way = land.streams(1).remove(0);
                let [x, y, _] = way[way.len() - 1];
                let from = eye(x + 0.05 * width, y - 0.1 * depth);
                (from, [0.45 * mx + 0.55 * x, my, from[2] + 0.2 * land.tall])
            }
            Kind::Desert => {
                // From a crest one sees over the next dunes.
                let y = |i: i32| (0.004 * f64::from(i) - 0.47) * depth;
                let all = (0..45).map(|i| eye(0., y(i)));
                let top = all.max_by(|a, b| a[2].total_cmp(&b[2]));
                let from = top.unwrap_or(eye(0., y(0)));
                (from, [0., from[1] + 30., from[2] - 1.2])
            }
        };
        let site = Site {
            id: String::new(),
            at: Vec3::ZERO,
            yaw: 0.,
        };
        self.stand(&site, from, to, 60.)
    }
}
