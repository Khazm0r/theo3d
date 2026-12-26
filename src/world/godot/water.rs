//! Moving water of an engine scene: one material and map for each surface,
//! areas that tell a game where the water is, and spray below falls.
use super::super::layout::Marsh;
use super::{Job, studio};
use crate::generate::basin::{Kind, Plan};
use serde_json::json;
use std::fmt::Write as _;
use theo_render::{Color, FinishPattern, Look, MaterialSpec};

/// Distance to the shore in the map: metres per unit and offset.
const SPREAD: [f64; 2] = [64., 4.];
/// No swamp is deeper.
const BOG: f64 = 1.5;

struct Surface<'a> {
    material: &'a MaterialSpec,
    plan: Option<&'a Plan>,
    falling: bool,
}
pub(super) struct Water<'a> {
    surfaces: Vec<Surface<'a>>,
    plans: &'a [Plan],
    marsh: Option<Marsh>,
}

fn linear(c: &Color) -> [f64; 3] {
    match c {
        Color::Linear(v) => *v,
        Color::Hex(s) => {
            let hex = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xffffff);
            [16, 8, 0].map(|shift| {
                let v = f64::from((hex >> shift) & 255u32) / 255.;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    libm::pow((v + 0.055) / 1.055, 2.4)
                }
            })
        }
    }
}
fn short(v: f64) -> f64 {
    (v * 1e4).round() / 1e4 + 0.
}

fn smokes(m: &MaterialSpec) -> bool {
    m.name.as_deref().is_some_and(|n| n.ends_with("Smoke"))
}

impl<'a> Water<'a> {
    pub fn new(job: &'a Job) -> Self {
        let plans = job.water.0.as_slice();
        let mut surfaces: Vec<Surface> = vec![];
        for m in job
            .prototypes
            .iter()
            .filter_map(|p| p.look.as_ref())
            .flat_map(|l| &l.materials)
        {
            let live = (m.transmission.is_some() || m.emission != [0.; 3])
                && m.detail.as_ref().is_some_and(|d| {
                    d.pattern == FinishPattern::Current && d.flow.as_ref().is_some_and(|f| f.live)
                });
            let Some(name) = m.name.as_deref().filter(|_| live) else {
                continue;
            };
            if surfaces
                .iter()
                .any(|s| s.material.name.as_deref() == Some(name))
            {
                continue;
            }
            // The falls of RiverWater are RiverFall.
            let own = |p: &&Plan| p.basin.water == name;
            let above = |p: &&Plan| {
                p.basin.falls > 0
                    && p.basin.water.strip_suffix("Water") == name.strip_suffix("Fall")
            };
            let plan = plans.iter().find(own);
            let falls = plans.iter().find(above).filter(|_| plan.is_none());
            let velocity = m
                .detail
                .as_ref()
                .and_then(|d| d.flow.as_ref())
                .map_or([0.; 3], |f| f.velocity);
            surfaces.push(Surface {
                material: m,
                plan: plan.or(falls),
                falling: velocity[2] < -0.5 * libm::hypot(velocity[0], velocity[1]).max(0.2),
            });
        }
        // No `lake` line describes the water of a swamp, its depth comes from
        // the ground. A wrong ground was reported long before.
        let marsh = (!surfaces.is_empty()).then(|| job.marsh().ok().flatten());
        Self {
            surfaces,
            plans,
            marsh: marsh.flatten(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }
    /// Shaders for lava and smoke, where a scene has them.
    fn others(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        let has = |smoke| {
            let mut dry = self.surfaces.iter().map(|s| s.material);
            dry.any(|m| m.transmission.is_none() && smokes(m) == smoke)
        };
        let lava = ("LavaShader", include_str!("lava.gdshader"));
        let smoke = ("SmokeShader", include_str!("smoke.gdshader"));
        let list = [(false, lava), (true, smoke)];
        list.into_iter().filter(move |l| has(l.0)).map(|l| l.1)
    }
    pub fn resource_count(&self) -> usize {
        if self.is_empty() {
            return 0;
        }
        let maps = self.surfaces.iter().filter(|s| s.plan.is_some()).count();
        let shapes: usize = self.plans.iter().map(|p| volumes(p).len()).sum();
        1 + self.others().count()
            + self.surfaces.len()
            + 2 * maps
            + shapes
            + self.marsh.as_ref().map_or(0, |m| 1 + m.pieces.len().max(1))
    }

    pub fn resources(&self, scene: &mut String, staged: Option<&Look>) {
        if self.is_empty() {
            return;
        }
        writeln!(
            scene,
            "\n[sub_resource type=\"Shader\" id=\"WaterShader\"]\ncode = {}",
            json!(include_str!("water.gdshader"))
        )
        .unwrap();
        for (id, code) in self.others() {
            writeln!(
                scene,
                "\n[sub_resource type=\"Shader\" id=\"{id}\"]\ncode = {}",
                json!(code)
            )
            .unwrap();
        }
        for (i, s) in self.surfaces.iter().enumerate() {
            if let Some(plan) = s.plan {
                let (side, data) = map(plan);
                writeln!(
                    scene,
                    "\n[sub_resource type=\"Image\" id=\"WaterMap{i}\"]\ndata = {{\"data\": PackedByteArray({data}), \"format\": \"RGBA8\", \"height\": {}, \"mipmaps\": false, \"width\": {}}}\n\n[sub_resource type=\"ImageTexture\" id=\"WaterTexture{i}\"]\nimage = SubResource(\"WaterMap{i}\")",
                    side[1], side[0]
                )
                .unwrap();
            }
            self.material(scene, i, s, staged);
        }
        for (i, plan) in self.plans.iter().enumerate() {
            for (j, v) in volumes(plan).iter().enumerate() {
                let points: Vec<_> = v
                    .points
                    .iter()
                    .flat_map(|p| [v.low, v.high].map(|z| [p[0], z, -p[1]]))
                    .flatten()
                    .map(|v| short(v).to_string())
                    .collect();
                writeln!(
                    scene,
                    "\n[sub_resource type=\"ConvexPolygonShape3D\" id=\"WaterShape{i}_{j}\"]\npoints = PackedVector3Array({})",
                    points.join(", ")
                )
                .unwrap();
            }
        }
        self.swamp(scene);
    }

    /// Depth and box of the water of a swamp.
    fn swamp(&self, scene: &mut String) {
        let Some(m) = &self.marsh else { return };
        let [w, h] = m.side;
        // Rows run along Godot +Z. Red is the root of the depth, no flow.
        let rows = m.depth.chunks(w).rev().flatten();
        let data: Vec<_> = rows
            .map(|d| {
                let root = (d / BOG).clamp(0., 1.).sqrt();
                format!("{},0,128,128", (root * 255.).round() as u8)
            })
            .collect();
        writeln!(
            scene,
            "\n[sub_resource type=\"Image\" id=\"MarshMap\"]\ndata = {{\"data\": PackedByteArray({}), \"format\": \"RGBA8\", \"height\": {h}, \"mipmaps\": false, \"width\": {w}}}",
            data.join(",")
        )
        .unwrap();
        if m.pieces.is_empty() {
            let [w, d] = m.frame[1].map(short);
            writeln!(
                scene,
                "\n[sub_resource type=\"BoxShape3D\" id=\"MarshShape0\"]\nsize = Vector3({w}, {BOG}, {d})"
            )
            .unwrap();
        }
        // Around cellars, in the frame of the scene.
        for (i, piece) in m.pieces.iter().enumerate() {
            let ends = [m.level - BOG, m.level].into_iter();
            let points = ends.flat_map(|z| piece.iter().map(move |p| [p[0], z, -p[1]]));
            let points: Vec<_> = points.flatten().map(|v| short(v).to_string()).collect();
            writeln!(
                scene,
                "\n[sub_resource type=\"ConvexPolygonShape3D\" id=\"MarshShape{i}\"]\npoints = PackedVector3Array({})",
                points.join(", ")
            )
            .unwrap();
        }
    }

    fn material(&self, scene: &mut String, i: usize, s: &Surface<'_>, staged: Option<&Look>) {
        let m = s.material;
        let Some(d) = &m.detail else { return };
        let Some(f) = &d.flow else { return };
        let Some(t) = &m.transmission else {
            self.lava(scene, i, s);
            return;
        };
        let absorb = linear(&t.attenuation).map(|v| short(-libm::log(v.max(1e-6)) / t.distance));
        let mut speed = f.velocity;
        let mut out = format!(
            "\n[sub_resource type=\"ShaderMaterial\" id=\"Water{i}\"]\nrender_priority = {}\nshader = SubResource(\"WaterShader\")\n",
            // Falls hang in front of the pools behind them.
            i32::from(s.falling)
        );
        let mut set = |k: &str, v: String| writeln!(out, "shader_parameter/{k} = {v}").unwrap();
        if let Some(plan) = s.plan {
            let [lo, size] = frame(plan);
            set("map", format!("SubResource(\"WaterTexture{i}\")"));
            set("mapped", "true".into());
            // Godot looks along -Y of Theo.
            set(
                "frame",
                format!(
                    "Vector4({}, {}, {}, {})",
                    short(lo[0]),
                    short(-lo[1] - size[1]),
                    short(size[0]),
                    short(size[1])
                ),
            );
            set("deep", short(deepest(plan)).to_string());
            speed = [0., plan.basin.speed.max(0.02), 0.];
            if plan.basin.kind == Kind::Sea {
                set("sea", "true".into());
            }
            if plan.basin.waves > 0. {
                set("waves", short(plan.basin.waves).to_string());
            }
        } else {
            set("deep", short(t.thickness).to_string());
        }
        if s.falling {
            set("falling", "true".into());
        }
        let [x, y, z] = speed.map(short);
        set("current", format!("Vector3({x}, {z}, {})", short(-y)));
        set(
            "absorb",
            format!("Vector3({}, {}, {})", absorb[0], absorb[1], absorb[2]),
        );
        set("scatter", studio::color(&t.scatter));
        set("tint", studio::color(&m.color));
        set("foam_color", studio::color(&f.color));
        set("foam", short(f.foam).to_string());
        set("shore", short(f.shore).to_string());
        set("grain", short(d.scale).to_string());
        set("relief", short(d.bump).to_string());
        set("gloss", short(m.roughness).to_string());
        if let Some(look) = staged {
            let sky = look.sky.as_ref().map_or(&look.background, |s| &s.horizon);
            let [r, g, b] = linear(sky);
            // Matched to the brightness of native pictures.
            let gain = short(0.72 * look.environment.min(4.));
            let _ = writeln!(
                out,
                "shader_parameter/mirror = {}",
                studio::color(&Color::Linear([r, g, b])).replace(", 1)", &format!(", {gain})"))
            );
        }
        scene.push_str(&out);
    }

    fn lava(&self, scene: &mut String, i: usize, s: &Surface<'_>) {
        let m = s.material;
        let grain = short(m.detail.as_ref().map_or(1., |d| d.scale));
        if smokes(m) {
            let tint = studio::color(&m.color);
            writeln!(scene, "\n[sub_resource type=\"ShaderMaterial\" id=\"Water{i}\"]\nshader = SubResource(\"SmokeShader\")\nshader_parameter/tint = {tint}\nshader_parameter/grain = {grain}").unwrap();
            return;
        }
        let mut out = format!(
            "\n[sub_resource type=\"ShaderMaterial\" id=\"Water{i}\"]\nshader = SubResource(\"LavaShader\")\n"
        );
        let mut set = |k: &str, v: String| writeln!(out, "shader_parameter/{k} = {v}").unwrap();
        if let Some(plan) = s.plan {
            let [lo, size] = frame(plan);
            set("map", format!("SubResource(\"WaterTexture{i}\")"));
            set("mapped", "true".into());
            set(
                "frame",
                format!(
                    "Vector4({}, {}, {}, {})",
                    short(lo[0]),
                    short(-lo[1] - size[1]),
                    short(size[0]),
                    short(size[1])
                ),
            );
            set("speed", short(0.12 * plan.basin.speed.max(0.1)).to_string());
        }
        let [r, g, b] = m.emission.map(short);
        set("glow", format!("Vector3({r}, {g}, {b})"));
        set("skin", studio::color(&m.color));
        set("grain", grain.to_string());
        scene.push_str(&out);
    }

    /// Properties of the root node.
    pub fn properties(&self, scene: &mut String) {
        if self.is_empty() {
            return;
        }
        let list: Vec<_> = self
            .surfaces
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{}: SubResource(\"Water{i}\")",
                    json!(s.material.name.as_deref().unwrap_or(""))
                )
            })
            .collect();
        writeln!(scene, "waters = {{{}}}", list.join(", ")).unwrap();
        let mut sprays = vec![];
        for plan in self.plans {
            let b = &plan.basin;
            for &lip in &plan.lips {
                let s = crate::script::build::garden::pool::station(plan, lip + 0.05);
                let throw = 0.3 * b.step.sqrt();
                let p = plan.world([0, 1].map(|k| s.at[k] + s.dir[k] * throw));
                let q = plan.world([0, 1].map(|k| s.at[k] + s.dir[k] * (throw + 1.)));
                let z = b.at[2] + s.level - b.drop;
                sprays.extend(
                    [
                        p[0],
                        z,
                        -p[1],
                        q[0] - p[0],
                        p[1] - q[1],
                        0.93 * s.half,
                        b.step,
                    ]
                    .map(|v| short(v).to_string()),
                );
            }
        }
        if !sprays.is_empty() {
            writeln!(scene, "sprays = PackedFloat32Array({})", sprays.join(", ")).unwrap();
        }
    }

    pub fn nodes(&self, scene: &mut String) {
        if self.is_empty() {
            return;
        }
        for (i, plan) in self.plans.iter().enumerate() {
            let b = &plan.basin;
            let kind = match b.kind {
                Kind::Lake => "lake",
                Kind::River => "river",
                Kind::Sea => "sea",
                Kind::Canal => "canal",
            };
            let material = self
                .surfaces
                .iter()
                .position(|s| s.material.name.as_deref() == Some(b.water.as_str()));
            let Some(k) = material else { continue };
            let group = if plan.lava() { "lava" } else { "water" };
            let [lo, size] = frame(plan);
            writeln!(
                scene,
                "\n[node name={} type=\"Area3D\" parent=\".\" groups=[\"{group}\"]]\ninput_ray_pickable = false\nmetadata/{group} = {{\"kind\": {}, \"level\": {}, \"depth\": {}, \"speed\": {}, \"at\": Vector3({}, {}, {}), \"yaw\": {}, \"frame\": Rect2({}, {}, {}, {}), \"rise\": {}, \"far\": {}, \"map\": SubResource(\"WaterMap{k}\")}}",
                json!(b.water),
                json!(kind),
                short(b.at[2] - b.drop),
                short(deepest(plan)),
                short(b.speed),
                short(b.at[0]),
                short(b.at[2]),
                short(-b.at[1]),
                short(b.yaw.to_radians()),
                short(lo[0]),
                short(-lo[1] - size[1]),
                short(size[0]),
                short(size[1]),
                short(b.step * b.falls as f64),
                short(if b.kind == Kind::Sea { b.size[1] } else { 0. }),
            )
            .unwrap();
            for j in 0..volumes(plan).len() {
                writeln!(
                    scene,
                    "\n[node name=\"Shape{j}\" type=\"CollisionShape3D\" parent={}]\nshape = SubResource(\"WaterShape{i}_{j}\")",
                    json!(b.water)
                )
                .unwrap();
            }
        }
        // After the lakes, which may lie in a swamp.
        if let Some(m) = &self.marsh {
            let [lo, size] = m.frame;
            let mid = [0, 1].map(|k| lo[k] + 0.5 * size[k]);
            writeln!(
                scene,
                "\n[node name=\"Marsh\" type=\"Area3D\" parent=\".\" groups=[\"water\"]]\ninput_ray_pickable = false\nmetadata/water = {{\"kind\": \"swamp\", \"level\": {}, \"depth\": {BOG}, \"speed\": 0.0, \"at\": Vector3(0, {}, 0), \"yaw\": 0.0, \"frame\": Rect2({}, {}, {}, {}), \"rise\": 0.0, \"far\": 0.0, \"map\": SubResource(\"MarshMap\")}}",
                short(m.level),
                short(m.level),
                short(lo[0]),
                short(-lo[1] - size[1]),
                short(size[0]),
                short(size[1])
            )
            .unwrap();
            let place = if m.pieces.is_empty() {
                [mid[0], m.level - 0.5 * BOG, -mid[1]].map(short)
            } else {
                [0.; 3]
            };
            let [x, y, z] = place;
            for i in 0..m.pieces.len().max(1) {
                writeln!(
                    scene,
                    "\n[node name=\"Shape{i}\" type=\"CollisionShape3D\" parent=\"Marsh\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, {x}, {y}, {z})\nshape = SubResource(\"MarshShape{i}\")"
                )
                .unwrap();
            }
        }
    }
}

/// An upright convex volume in world coordinates.
struct Volume {
    points: Vec<[f64; 2]>,
    low: f64,
    high: f64,
}
fn volumes(plan: &Plan) -> Vec<Volume> {
    let b = &plan.basin;
    let volume = |points: Vec<[f64; 2]>, level: f64| {
        let high = b.at[2] - b.drop + level + 0.5 * b.waves;
        Volume {
            points: hull(points.into_iter().map(|p| plan.world(p)).collect()),
            low: b.at[2] - b.drop + level - deepest(plan),
            high,
        }
    };
    match b.kind {
        Kind::Lake => vec![volume(plan.shore.iter().step_by(4).copied().collect(), 0.)],
        Kind::River => {
            // Pieces of a few stations that never cross a fall.
            let n = plan.stations.len();
            let size = n.div_ceil(24).max(2);
            let mut all = vec![];
            let mut from = 0;
            while from + 1 < n {
                let level = plan.stations[from].level;
                let mut to = (from + size).min(n - 1);
                if let Some(k) = (from..=to).find(|&k| plan.stations[k].level != level) {
                    to = k;
                }
                let sides = plan.stations[from..=to].iter().flat_map(|s| {
                    [-s.half, s.half].map(|h| [s.at[0] - s.dir[1] * h, s.at[1] + s.dir[0] * h])
                });
                all.push(volume(sides.collect(), level));
                from = to;
            }
            all
        }
        Kind::Canal => {
            let [x, y] = b.size.map(|v| 0.5 * v);
            vec![volume(vec![[-x, -y], [x, -y], [x, y], [-x, y]], 0.)]
        }
        Kind::Sea => {
            let w = 0.5 * b.size[0];
            let far = [[-w, b.size[1]], [w, b.size[1]]];
            (0..8)
                .map(|i| {
                    let [x, y] = [i, i + 1].map(|k| w * (f64::from(k) / 4. - 1.));
                    let mut points: Vec<_> = (0..=4)
                        .map(|k| plan.beach(x + (y - x) * f64::from(k) / 4., 0.))
                        .collect();
                    points.extend([[x, far[0][1]], [y, far[1][1]]]);
                    volume(points, 0.)
                })
                .collect()
        }
    }
}
fn hull(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut h: Vec<[f64; 2]> = vec![];
        for q in points {
            while h.len() > 1 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0. {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut all = half(&mut p.iter().copied());
    all.extend(half(&mut p.iter().rev().copied()));
    all
}

/// Greatest depth of water, with the pools below falls.
fn deepest(plan: &Plan) -> f64 {
    let b = &plan.basin;
    b.depth * if b.falls > 0 { 1.5 } else { 1. } + 0.05
}
/// Lower corner and size of the map in local metres.
fn frame(plan: &Plan) -> [[f64; 2]; 2] {
    let [lo, hi] = plan.frame();
    // Far out a sea is the same everywhere.
    let top = if plan.basin.kind == Kind::Sea {
        hi[1].min(lo[1] + 90.)
    } else {
        hi[1] + 0.5
    };
    let lo = [lo[0] - 0.5, lo[1] - 0.5];
    [lo, [hi[0] + 0.5 - lo[0], top - lo[1]]]
}
fn map(plan: &Plan) -> ([usize; 2], String) {
    let b = &plan.basin;
    let [lo, size] = frame(plan);
    let long = size[0].max(size[1]);
    let full = (long / 0.4).clamp(32., 128.);
    let side = size.map(|v| ((full * v / long).ceil() as usize).max(8));
    let mut data = String::with_capacity(side[0] * side[1] * 14);
    let rise = b.step * b.falls as f64;
    for j in 0..side[1] {
        // Rows run along Godot +Z.
        let y = lo[1] + size[1] * (1. - (j as f64 + 0.5) / side[1] as f64);
        for i in 0..side[0] {
            let p = [lo[0] + size[0] * (i as f64 + 0.5) / side[0] as f64, y];
            let s = plan.spot(p);
            let depth = (s.level - b.drop - plan.bed(p, s)).max(0.);
            let second = if b.kind == Kind::River {
                if rise > 0. { s.level / rise } else { 0. }
            } else {
                (s.inside + SPREAD[1]) / SPREAD[0]
            };
            // Slower beside the banks.
            let pace = match b.kind {
                Kind::Lake => 0.,
                Kind::Sea => 0.3,
                _ => 0.35 + 0.65 * (s.inside / (0.4 * plan.reach())).clamp(0., 1.),
            };
            let bytes = [
                (depth / deepest(plan)).sqrt(),
                second,
                0.5 + 0.5 * s.flow[0] * pace,
                0.5 - 0.5 * s.flow[1] * pace,
            ];
            for v in bytes {
                if !data.is_empty() {
                    data.push(',');
                }
                let _ = write!(data, "{}", (v.clamp(0., 1.) * 255.).round() as u8);
            }
        }
    }
    (side, data)
}
