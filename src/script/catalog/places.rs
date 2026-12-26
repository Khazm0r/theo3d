use super::*;
use serde_json::json;
use theo_geom::Vec3;

/// `ground=meadow` of an area as options of its ground line.
pub(super) fn soils(w: &mut Words<'_>, season: &str) -> Result<String> {
    soils_of(w, season, None)
}
/// The same for an area that has soils of its own.
pub(super) fn soils_of(w: &mut Words<'_>, season: &str, usual: Option<&str>) -> Result<String> {
    use super::super::compile::ground::{SEASONS, one_of};
    let own = w.pop("season");
    let Some(cover) = w.pop("ground").or(usual) else {
        if own.is_some() {
            return Err(error("season= needs soils, add ground=meadow").detail("option", "season"));
        }
        return Ok(String::new());
    };
    let cover = one_of("ground", cover, &theo_render::COVERS)?;
    let season = one_of("season", own.unwrap_or(season), &SEASONS)?;
    let mut text = format!(" cover={cover}");
    if season != "summer" {
        text += &format!(" season={season}");
    }
    for key in ["grass", "flowers"] {
        if let Some(v) = w.pop(key) {
            text += &format!(" {key}={v}");
        }
    }
    Ok(text)
}

/// Light of open landscapes: sky, horizon, sun and its angle and power, the
/// direction to it, light from the sky, air and its density, and the density
/// and height of the mist on the ground.
type Climate = (
    &'static str,
    [&'static str; 3],
    [f64; 2],
    [f64; 3],
    f64,
    (&'static str, f64),
    [f64; 2],
);
const CLIMATES: [Climate; 4] = [
    (
        "desert_sun",
        ["5f97cf", "e9dcc4", "ffe2b8"],
        [1., 3.7],
        [-0.8, -0.28, 0.6],
        0.62,
        ("d9c8a8", 0.0008),
        [0., 1.],
    ),
    (
        "swamp_mist",
        ["8a9a93", "c2c6b4", "f3e6c4"],
        [9., 1.7],
        [-0.55, 0.75, 0.62],
        0.72,
        ("aab09c", 0.011),
        [0.8, 1.6],
    ),
    (
        "sea_breeze",
        ["4f92d6", "dbe8ee", "fff0d8"],
        [1., 3.],
        [-0.75, -0.35, 0.72],
        0.75,
        ("c3d5de", 0.0006),
        [0., 1.],
    ),
    (
        "ash_glow",
        ["37363c", "8f6b5a", "ffd9b8"],
        [3., 4.2],
        [-0.7, -0.42, 0.42],
        0.95,
        ("6b544a", 0.0014),
        [0., 1.],
    ),
];

impl Area {
    /// `floor=straw` of a hall or cave, as a material of soils.
    pub(super) fn floor(&mut self, w: &mut Words<'_>) -> Result<Option<String>> {
        use super::super::compile::ground::one_of;
        let Some(cover) = w.pop("floor") else {
            return Ok(None);
        };
        let cover = one_of("floor", cover, &theo_render::COVERS)?;
        // One material per cover serves several rooms.
        let name = format!("ThGround{}{}", cover[..1].to_uppercase(), &cover[1..]);
        if self.made.insert(name.clone()) {
            self.emit(&format!("mat {name} ground={cover}"))?;
        }
        Ok(Some(name))
    }

    pub(super) fn biome(&mut self, w: &mut Words<'_>) -> Result<()> {
        let kind = w.name()?;
        let season = if w.has() { w.name()? } else { "autumn" };
        if !matches!(season, "autumn" | "winter" | "summer") {
            return Err(error("use summer, autumn or winter"));
        }
        let density = w.limited("density", 1., 0.1, 2.)?;
        let tile = w.limited_len("radius", 30., 24., 100.)?;
        let (relief, trees) = match kind {
            "ancient_forest" => (4., 36.),
            "alpine" => (8., 53.),
            "heath" => (2., 12.),
            _ => return Err(error("use biome ancient_forest, alpine or heath")),
        };
        let cells = self.quality.pick(12, 27, 48);
        let soil = soils(w, season)?;
        let count = (trees * density).round().max(3.) as usize;
        let edge = tile - 2.;
        let left = -edge;
        let rows = (count / 3).max(1);
        self.emit(&format!(
            "ground size={tile} cells={cells} relief={relief} plaza=21 collision=true{soil}"
        ))?;
        if kind == "ancient_forest" {
            self.piece("ThCanopy", "oak", " variants=2")?;
            self.piece("ThVault", "buttress", "")?;
            self.emit(
                "put ThVault -6.64,-9.31,0 yaw=62 scale=1.27
put ThVault 13.41,1.96,0 yaw=156 scale=1.42
put ThVault 16,9,0 yaw=162 scale=1.67
put ThVault -13,6,0 yaw=23 scale=1.61",
            )?;
        } else {
            self.piece("ThCanopy", "fir", " variants=2")?;
        }
        self.emit(&format!("trail ThCanopy {rows} {left},-11,0 -17,11,0 -12,{edge},0 snap=true jitter=1.43 yaw=0,360 scale=0.91,1.94
trail ThCanopy {rows} {edge},-11,0 17,13,0 14,{edge},0 snap=true jitter=1.3 yaw=0,360 scale=0.9,1.95 seed=781
trail ThCanopy {} -14,{edge},0 15,{edge},0 snap=true jitter=1.3 yaw=0,360 scale=0.81,1.88 seed=569",count-2*rows))?;
        self.piece("ThScarp", "river_rock", " variants=2")?;
        self.emit(&format!("trail ThScarp 12 {left},-8,0 -15,8,0 -14,{edge},0 snap=true jitter=2.2 yaw=0,360 scale=1.72,4.73
trail ThScarp 12 {edge},-9,0 16,13,0 15,{edge},0 snap=true jitter=1.31 yaw=0,360 scale=1.63,4.42 seed=62
trail ThScarp 5 -16,{edge},0 -5,{edge},0 snap=true jitter=1.42 yaw=0,360 scale=2.01,4.16 seed=191
trail ThScarp 5 5,{edge},0 15,{edge},0 snap=true jitter=1.32 yaw=0,360 scale=1.76,3.91 seed=419"))?;
        if kind == "heath" {
            self.emit(
                "asset ThHeather grass height=0.69 blades=28 flowers=true variants=3
scatter ThHeather 260 -20,-11,20,20 exclude=-3,-16,10,14 snap=true scale=0.71,1.49",
            )?;
        }
        Ok(())
    }

    pub(super) fn landmark(&mut self, w: &mut Words<'_>) -> Result<()> {
        let kind = w.name()?;
        let (width, offset) = match kind {
            "fallen_bell" => (12., [5.85, 7.92, -0.07]),
            "spire" => (5., [5.6, 6., 0.]),
            "gate" => (10., [0., 12., 0.]),
            "oak" => (9., [5., 6., 0.]),
            _ => return Err(error("use landmark fallen_bell, gate, spire or oak")),
        };
        let name = ident(w.pop("id").unwrap_or("ThLandmark"))?;
        let scale = w.limited_len("scale", width, 0.1, 100.)? / width;
        let [x, y, z] = w.position("at", Vec3::from_array(offset))?.to_array();
        let yaw = w.opt("yaw", 0.)?;
        self.piece(
            name,
            kind,
            &format!(" at={x},{y},{z} scale={scale} yaw={yaw}"),
        )
    }

    pub(super) fn settlement(&mut self, w: &mut Words<'_>) -> Result<()> {
        let style = w.name()?;
        let d = w.limited("density", 0.7, 0.1, 1.)?;
        let n = (d * 5.).round().max(1.) as usize;
        let kind = match style {
            "gothic_ruins" => "cloister",
            "village" => "lodge",
            _ => return Err(error("use settlement gothic_ruins or village")),
        };
        self.piece("ThFront", kind, "")?;
        self.piece("ThWalk", "paving", " variants=3 colliders=1")?;
        self.piece("ThBeacon", "lamp", "")?;
        self.emit(&format!(
            "row ThFront {n} -6.25,-6.76,0 -0.875,5.37,0 yaw=79.8
row ThWalk 10 -2.91,-16,0.082 0,3,0
row ThBeacon 3 -3.2,-6.6,0.01 0,7.44,0"
        ))?;
        if d >= 0.4 {
            self.piece(
                "ThPassage",
                "gate",
                " at=-0.39,15.58,-0.03 yaw=-4.5 scale=0.89",
            )?;
        }
        if style == "gothic_ruins" {
            self.piece("ThSteps", "stairs", " at=-3.21,-4.88,0.01 yaw=48.24")?;
            self.emit(
                "model ThGallery at=-6.42,-3.12,0.01
  box ThSlate 0,0,0.68 2.92,2.4,1.49
  paving ThCut/ThStone 4 3 0.73,0.8,0.24 at=-1.46,-1.2,1.43
  arcade ThStone 2 1.41 0.68 rise=0.51 rim=0.081 trim=ThCut at=-1.42,-1.14,1.44 open=true
end",
            )?;
        } else if d >= 0.55 {
            self.emit("row ThFront 2 13.16,-2,0 0.04,-5.7,0 yaw=-90")?;
        }
        if d > 0.81 {
            self.piece("ThKeep", "spire", " at=-10.81,10.08,-0.31 scale=1.22")?;
        }
        Ok(())
    }

    pub(super) fn river(&mut self, w: &mut Words<'_>) -> Result<()> {
        let kind = w.name()?;
        let falls = match kind {
            "mountain" => 2,
            "stream" => 0,
            _ => return Err(error("use river mountain or stream")),
        };
        let n = match w.pop("waterfalls") {
            None => falls,
            Some("0") => 0,
            Some(value) => count(value, 5)?,
        };
        let width = w.limited_len("width", 4., 0.7, 8.)?;
        let default = Vec3::new(5.69 + width * 0.5, -2.91, 0.);
        let [x, y, z] = w.position("at", default)?.to_array();
        let yaw = w.opt("yaw", -13.6)?;
        let q = self.quality;
        let across = q.pick(8, 19, 32);
        let steps = q.pick(4, 8, 14);
        let streams = q.pick(2, 5, 8);
        let drops = q.pick(8, 38, 86);
        let lines = q.pick(4, 9, 16);
        let half = width * 0.5;
        let radius = (width * 0.14).min(0.59);
        let waves = if kind == "mountain" { 0.034 } else { 0.019 };
        // Generate the upper terraces first. Each lip is above a backing
        // ledge. Shared local coordinates keep the impact and wakes attached.
        self.emit(&format!("model ThCourse at={x},{y},{z} yaw={yaw}"))?;
        for i in (0..n).rev() {
            let a = i as f64;
            let y = 1.52 + 1.24 * a;
            let z = 0.132 + 1.09 * a;
            let v = width * (0.59 - a * 0.042);
            let f = if i % 2 == 0 { 1. } else { -1. };
            let k = f * width * 0.049;
            let h = z + 1.09;
            self.emit(&format!("  boulder ThSlate/ThStone {},0.91,{} at={k},{},{} layers=2 sides={across}
  wall ThSlate/ThStone 4 2 {},0.54,0.57 at={},{},{z} wear=0.6
  fall ThWater {k},{},{h},{v} {k},{},{},{} 0,{},{},{} 0,{y},{z},{} streams={streams} splash={drops} waves=0.018 foamlines={lines} steps=5 flecks={drops}",
                half*0.88,h*0.43,y+1.37,h*0.38,width*0.25,-half,y+0.51,y+1.47,y+0.72,h-0.012,v*0.92,y+0.41,z+0.82,v*0.86,v*1.13))?;
        }
        if n > 0 {
            self.emit(&format!(
                "  boulder ThSlate {},0.86,0.52 at={},1.42,.19 layers=2
  boulder ThSlate {},0.77,.68 at={},1.93,.32 layers=3",
                radius * 1.03,
                -half,
                radius * 1.31,
                half
            ))?;
        }
        let impact = if n > 0 { " impact=auto" } else { "" };
        let start = if n > 0 { 2.15 } else { 19.5 };
        self.emit(&format!("  boulder ThSlate {},0.59,0.43 at={},-3.1,0.135 sides={across}
  boulder ThStone {},0.43,0.36 at={},-8.6,0.03 sides={across}
  brook ThWater 0,{start},0.139,{width} 0.24,0.43,0.128,{} -0.37,-3.43,0.107,{} 0.4,-7.16,0.093,{} -0.42,-10.52,0.083,{} 1.15,-15.21,0.074,{} 2.71,-20,0.07,{} waves={waves} steps={steps} across={across} foamlines={lines} flecks={drops} foamwidth=0.014 minfoam=0.0038 bank=ThSlate/ThStone radius={radius} stones=29 rocks=auto{impact}
end",radius*0.84,half*0.61,radius*0.61,-half*0.34,width*1.08,width*0.88,width*1.13,width*0.93,width*1.17,width*1.12))?;
        if n > 0 {
            self.emit(&format!("model ThSpill at={x},{y},{z} yaw={yaw}"))?;
            for i in 0..n {
                let v = i as f64;
                let (y, z) = (2.18 + v * 1.24, 1.18 + v * 1.09);
                self.emit(&format!(
                    "  fern ThMoss/ThLeaf .65 fronds=6 pairs=7 at={},{y},{z}
  ivy ThMoss/ThRust {x0},{y},{z},.036 {x0},{y1},{z1},.031 {x1},{y2},{z2},.009 leaves=17 size=.159
  boulder ThSlate {},.53,.39 at={},{y},{z} layers=2",
                    half * 0.91,
                    radius,
                    half * 1.14,
                    x0 = -half * 0.83,
                    y1 = y - 0.31,
                    z1 = z - 0.23,
                    x1 = -half * 0.98,
                    y2 = y - 0.39,
                    z2 = z - 0.89
                ))?;
            }
            self.emit("end")?;
        }
        Ok(())
    }

    pub(super) fn decorate(&mut self, w: &mut Words<'_>) -> Result<()> {
        let density = w.limited("density", 1., 0.1, 2.)?;
        if !w.has() {
            return Err(error("list decorations: moss roots leaves debris"));
        }
        let mut used = BTreeSet::new();
        while w.has() {
            let name = w.name()?;
            if !used.insert(name) {
                return Err(error("duplicate decoration"));
            }
            let (id, kind, n, scale) = match name {
                "roots" => ("ThRoots", "root", 24., "0.58,1.79"),
                "moss" => ("ThFern", "moss", 136., "0.65,1.79"),
                "leaves" => ("ThDrift", "leaves", 231., "0.63,1.66"),
                "debris" => ("ThRubble", "debris", 98., "0.67,1.61"),
                _ => return Err(error("use decorate moss roots leaves debris")),
            };
            let n = (n * density).round().max(2.) as usize;
            let opts = if name == "leaves" { "" } else { " variants=2" };
            self.piece(id, kind, opts)?;
            if name == "leaves" {
                self.emit(&format!(
                    "scatter {id} {n} -3,-15,2.51,13.87 z=0.094 scale={scale} yaw=0,360"
                ))?;
                continue;
            }
            self.emit(&format!(
                "scatter {id} {n} -15,-11,17,14 exclude=-3.28,-12,8.48,4.5 scale={scale} yaw=0,360"
            ))?;
            if name == "roots" {
                self.emit(
                    "put ThRoots -5.21,-8.73,0 scale=1.36 yaw=27
put ThRoots 6.37,3.8,0 scale=1.76 yaw=-21
put ThRoots 3.17,-11,0.04 scale=.91 yaw=104",
                )?;
            } else {
                self.emit(&format!("trail {id} {} -2.96,-13,0.017 -3.07,0,0.023 -3.31,13,0.01 jitter=0.47 scale={scale} yaw=0,360
trail {id} {} 2.92,-14,0.06 3.36,-6,0.04 3.31,4,0.09 jitter=0.49 scale={scale} yaw=0,360 seed=457",n/2,n/2))?;
            }
        }
        Ok(())
    }

    pub(super) fn lighting(&mut self, w: &mut Words<'_>) -> Result<()> {
        let kind = w.name()?;
        let (sky, horizon, color, power, angle, environment, air) = match kind {
            "golden_morning" => ("87b4d7", "fff2df", "ffe0b5", 2.63, 7.8, 0.65, "a5afbc"),
            "overcast" => ("9bafbf", "d8e6e9", "e9f4ff", 1.14, 32., 0.93, "93a5b1"),
            "blue_hour" => ("303965", "da9d7e", "ffc299", 0.76, 9., 0.54, "8882af"),
            _ if CLIMATES.iter().any(|c| c.0 == kind) => return self.sky(kind, w),
            _ => {
                return Err(error(
                    "use lighting golden_morning, overcast, blue_hour, desert_sun, swamp_mist, sea_breeze or ash_glow",
                ));
            }
        };
        let q = self.quality;
        let size = number_list::<2>(
            w.pop("size")
                .unwrap_or(q.pick("480,270", "800,450", "1280,720")),
        )?;
        if size
            .iter()
            .any(|v| v.fract() != 0. || !(1.0..=8192.).contains(v))
        {
            return Err(error("use size=width,height with integers in 1..8192"));
        }
        let samples = w.n("samples", q.pick(2, 8, 32), 512)?;
        let exposure = w.limited("exposure", 0.02, -8., 8.)?;
        let sun = w.limited("sun", power, 0.01, 12.)?;
        let fog = w.limited("mist", 0.0071, 0., 0.25)?;
        let shaft = match w.pop("shaft") {
            Some("true") => true,
            Some("false") => false,
            // It falls on the middle of a small scene. In a wide one this is
            // a round patch on whatever stands there.
            None => kind == "golden_morning" && !self.wide,
            _ => return Err(error("use shaft=true or shaft=false")),
        };
        if !self.camera {
            self.emit("camera -.62,-16.77,3.69 .23,6.65,3.53 fov=42")?;
        }
        let mut studio = json!({"size":size.map(|v|v as usize),"samples":samples,"seed":142,
            "sampling":"stratified","denoise":true,"time":1.28,
            "sky":{"zenith":sky,"horizon":horizon,"ground":"685649"},
            "background":sky,"environment":environment,"exposure":exposure,"contrast":1.115,
            "film":{"toe":0.007,"shoulder":0.67,"saturation":1.02,"bleach":0.24},
            "direct_limit":8.85,"indirect_limit":3.55,
            "bloom":{"threshold":1.16,"strength":0.15,"radius":0.032}});
        if fog > 0. {
            studio["atmosphere"] = json!({"density":fog,"start":3.7,"distance":96,"steps":q.pick(5,9,14),
                "color":air,"anisotropy":0.29,"mist":{"height":1.2,"falloff":0.093,"halo":0.31,"strength":0.59,
                "scale":0.54,"drift":[0.15,0.07,0.02],"seed":11}});
        }
        let direct = json!({"from":[0.56,-0.36,1.],"angle":angle,"power":sun,"color":color});
        self.emit(&format!(
            "studio {studio}
bounce {} 1,4,14,5.6,0.37 1,-9,9,3.4,0.21 sky=true
light {direct}",
            q.pick(1, 2, 3)
        ))?;
        if shaft {
            self.emit(r#"light {"at":[3.55,-0.5,4.76],"power":63,"radius":0.55,"range":13.6,"color":"ffdbb2","game":false}"#)?;
            self.emit("shaft 3.13,9.34,18.55 -0.43,2.13,0.14 3460 color=ffdeac cone=6,18 volume=2.49 range=35 breakup=0.86 seed=73 scale=2.7,0.67 rotate=31 cutoff=0.09")?;
        }
        Ok(())
    }

    /// A lighting without lamps and shafts, for a wide view.
    fn sky(&mut self, kind: &str, w: &mut Words<'_>) -> Result<()> {
        let all = CLIMATES.iter().find(|c| c.0 == kind);
        let &(_, [zenith, horizon, color], [angle, power], from, fill, (air, thick), [mist, high]) =
            all.ok_or_else(|| error("unknown lighting"))?;
        let q = self.quality;
        let usual = q.pick("480,270", "800,450", "1280,720");
        let size = number_list::<2>(w.pop("size").unwrap_or(usual))?;
        if size
            .iter()
            .any(|v| v.fract() != 0. || !(1.0..=8192.).contains(v))
        {
            return Err(error("use size=width,height with integers in 1..8192"));
        }
        let samples = w.n("samples", q.pick(2, 8, 32), 512)?;
        let exposure = w.limited("exposure", 0.02, -8., 8.)?;
        let sun = w.limited("sun", power, 0.01, 12.)?;
        let fog = w.limited("mist", thick, 0., 0.25)?;
        if w.flag("shaft")? {
            let why = format!("lighting {kind} has no shaft, leave the option out");
            return Err(error(why).detail("option", "shaft"));
        }
        if !self.camera {
            self.emit("camera -.62,-16.77,3.69 .23,6.65,3.53 fov=60")?;
        }
        let mut studio = json!({"size":size.map(|v|v as usize),"samples":samples,"seed":142,
            "sampling":"stratified","denoise":true,"time":1.28,
            "sky":{"zenith":zenith,"horizon":horizon,"ground":"685649"},
            "background":zenith,"environment":fill,"exposure":exposure,"contrast":1.1,
            "film":{"toe":0.007,"shoulder":0.67,"saturation":1.04,"bleach":0.12},
            "direct_limit":8.85,"indirect_limit":3.55,
            "bloom":{"threshold":1.2,"strength":0.14,"radius":0.03}});
        if fog > 0. {
            studio["atmosphere"] = json!({"density":fog,"start":6,"distance":if mist > 0. {160} else {700},
                "steps":q.pick(5,9,14),"color":air,"anisotropy":0.35});
            if mist > 0. {
                studio["atmosphere"]["mist"] = json!({"height":high,"falloff":0.7,"halo":0.2,"strength":mist,
                    "scale":0.09,"drift":[0.15,0.07,0.02],"seed":11});
            }
        }
        self.emit(&format!(
            "studio {studio}
bounce {} 1,4,14,5.6,0.37 1,-9,9,3.4,0.21 sky=true
light {}",
            q.pick(1, 2, 3),
            json!({"from":from,"angle":angle,"power":sun,"color":color})
        ))
    }
}
