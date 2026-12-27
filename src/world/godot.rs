//! The scene embeds the compact numerical data. No JSON or binary file
//! inclusion rules are required when the Godot project itself is exported.
mod ground;
mod marks;
pub(super) mod studio;
mod surface;
mod tiles;
pub(super) use tiles::land;
mod water;
mod windows;
use super::check::Fallen;
use super::{Batch, Bounds, Job, Model, Path, Result, Value, Zone, fs, json, point};
use crate::game::collision::{HeightField, godot_size, godot_vec};
use std::fmt::Write as _;
use theo_geom::Vec3;

/// Figures from Anima. They live in their own file and keep all their clips.
pub(super) struct Actors {
    clip: String,
    repeat: bool,
    rest: String,
    arrivals: Vec<(String, [f64; 3])>,
}
impl Actors {
    pub fn from_report(report: &Value) -> Option<Self> {
        let clip = |v: &Value| v["clip"].as_str().map(str::to_owned);
        let actor = &report["actor"];
        if actor.is_object() {
            let to = [0, 1, 2].map(|i| actor["to"][i].as_f64().unwrap_or(0.));
            return Some(Self {
                clip: clip(actor)?,
                repeat: actor["repeat"] == true,
                rest: actor["rest"].as_str().unwrap_or("").to_owned(),
                arrivals: vec![(actor["id"].as_str()?.to_owned(), to)],
            });
        }
        Some(Self {
            clip: clip(&report["duel"])?,
            repeat: false,
            rest: String::new(),
            arrivals: Vec::new(),
        })
    }

    // Names were checked as identifiers by the script. JSON quoting matches TSCN.
    fn node(&self, scene: &mut String) {
        let arrivals: Vec<_> = self
            .arrivals
            .iter()
            .map(|(id, [x, y, z])| format!("{}: Vector3({x}, {z}, {})", json!(id), -y))
            .collect();
        writeln!(
            scene,
            r#"
[node name="Actors" parent="." instance=ExtResource("3_actors")]
script = ExtResource("4_actors")
clip = &{}
repeat = {}
rest = &{}
arrivals = {{{}}}"#,
            json!(self.clip),
            self.repeat,
            json!(self.rest),
            arrivals.join(", ")
        )
        .unwrap();
    }
}

/// Fine structure as a world.gd before 1.4 reads it. A receipt with
/// `--delta` may replace world.tscn beside such a file.
fn finishes(job: &Job, models: &[Model]) -> Option<String> {
    use theo_render::FinishPattern::*;
    let meadow = "Meadow".to_owned();
    let mut all = std::collections::BTreeMap::new();
    for p in job.prototypes.iter().filter(|p| p.atlas.is_none()) {
        for m in p.look.iter().flat_map(|l| &l.materials) {
            let (Some(name), Some(d)) = (&m.name, &m.detail) else {
                continue;
            };
            let stretch = match d.pattern {
                Stone | Oxide | Moss => 1.,
                Bark | Root => 5.,
                _ => continue,
            };
            if m.texture.is_none() && m.transmission.is_none() {
                all.insert(name, [d.scale, d.bump, d.contrast, d.seed.into(), stretch]);
            }
        }
    }
    // The generated ground of a scene.
    if models.iter().any(|m| m.terrain.is_some()) {
        all.entry(&meadow).or_insert([0.9, 0.12, 0.55, 0., 1.]);
    }
    (!all.is_empty()).then(|| json!(all).to_string())
}

/// Rooms as markers, grouped by building. `size` is width, height and depth.
/// In a ruin `closed` says that nobody gets there, `stand` where the floor is
/// left if it is gone below the marker.
fn places(scene: &mut String, zones: &[Zone], fallen: &[Fallen]) {
    if zones.is_empty() {
        return;
    }
    scene.push_str("\n[node name=\"Rooms\" type=\"Node3D\" parent=\".\"]\n");
    let mut group = "";
    for z in zones {
        if group != z.group {
            group = &z.group;
            writeln!(
                scene,
                "\n[node name=\"{group}\" type=\"Node3D\" parent=\"Rooms\"]"
            )
            .unwrap();
        }
        writeln!(
            scene,
            "\n[node name=\"{}\" type=\"Marker3D\" parent=\"Rooms/{group}\"]\nposition = {}\nrotation = Vector3(0, {}, 0)\nmetadata/size = {}",
            z.name,
            godot_vec(z.at),
            z.yaw.to_radians(),
            godot_size(z.size)
        )
        .unwrap();
        if let Some(n) = z.sides {
            writeln!(scene, "metadata/sides = {n}").unwrap();
        }
        let same = |f: &&Fallen| f.zone.group == z.group && f.zone.name == z.name;
        match fallen.iter().find(same).map(|f| f.stand) {
            Some(Some(p)) => writeln!(scene, "metadata/stand = {}", godot_vec(p)).unwrap(),
            Some(None) => scene.push_str("metadata/closed = true\n"),
            None => {}
        }
    }
}

/// The root node with all placements.
fn placed(
    scene: &mut String,
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    far: &super::far::Far,
    lamps: &super::lamps::Lamps,
) {
    let levels: Vec<_> = models
        .iter()
        .map(|m| m.levels.iter().map(|l| l.distance).collect::<Vec<_>>())
        .collect();
    let groups: Vec<_> = batches
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let [x, y, z] = b.center;
            let mut row = json!([b.model, b.first, b.items.len(), x, z, -y, b.radius]);
            if let Some(home) = far.of.get(i).copied().flatten() {
                row.as_array_mut().unwrap().push(json!(home));
            }
            row
        })
        .collect();
    writeln!(
        scene,
        r#"
[node name="TheoWorld" type="Node3D"]
script = ExtResource("1_script")
library = ExtResource("2_mesh")
eye = {}
cutoff = {}
levels = {}
batches = {}"#,
        godot_vec(point(job.view)),
        job.far,
        json!(levels),
        json!(groups)
    )
    .unwrap();
    scene.push_str("placements = PackedFloat32Array(");
    let mut sep = "";
    for p in batches.iter().flat_map(|b| &b.items) {
        let [x, y, z] = p.at;
        write!(scene, "{sep}{x},{z},{},{},{}", -y, p.yaw, p.scale).unwrap();
        sep = ",";
    }
    scene.push_str(")\n");
    let used: std::collections::BTreeSet<_> = batches.iter().map(|b| b.model).collect();
    let ends = used
        .into_iter()
        .filter_map(|i| Some(format!("{i}: {}", job.prototypes[i].until?)));
    let ends: Vec<_> = ends.collect();
    if !ends.is_empty() {
        writeln!(scene, "ends = {{{}}}", ends.join(", ")).unwrap();
    }
    let open: std::collections::BTreeSet<_> = (batches.iter().enumerate())
        .filter(|(i, _)| far.of.get(*i).copied().flatten().is_none())
        .map(|(_, b)| b.model)
        .collect();
    let casts = far.casts.iter().filter(|(i, _)| open.contains(i));
    let casts: Vec<_> = casts.map(|(i, k)| format!("{i}, {k}")).collect();
    if !casts.is_empty() {
        writeln!(scene, "casts = PackedInt32Array({})", casts.join(", ")).unwrap();
    }
    let near = dense(job, models, batches);
    if !near.is_empty() {
        let near: Vec<_> = near.iter().map(usize::to_string).collect();
        writeln!(scene, "dense = PackedInt32Array({})", near.join(", ")).unwrap();
    }
    if !far.homes.is_empty() {
        let cut = |v: f64| (v * 1000.).round() / 1000.;
        let homes: Vec<_> = far
            .homes
            .iter()
            .map(|h| {
                let row = [
                    h.middle.x,
                    h.middle.z,
                    -h.middle.y,
                    h.radius,
                    h.at.x,
                    h.at.z,
                    -h.at.y,
                    h.yaw,
                ];
                json!(
                    [h.model]
                        .iter()
                        .map(|m| json!(m))
                        .chain(row.map(|v| json!(cut(v))))
                        .chain([json!(h.near), json!(h.shade)])
                        .collect::<Vec<_>>()
                )
            })
            .collect();
        writeln!(
            scene,
            "homes = {}\nreach = {:.1}\nmiddle = {:.1}",
            json!(homes),
            super::far::REACH,
            super::far::NEAR
        )
        .unwrap();
        let own: std::collections::BTreeSet<_> = super::lamps::bearers(job, models).collect();
        let bare = batches.iter().enumerate().filter(|(i, b)| {
            let home = far.of.get(*i).copied().flatten();
            home.is_some_and(|h| own.contains(&b.model) || far.homes[h].inside.contains(&b.model))
        });
        let bare: Vec<_> = bare.map(|(i, _)| i.to_string()).collect();
        writeln!(scene, "bare = PackedInt32Array({})", bare.join(", ")).unwrap();
        windows::rows(scene, far, lamps);
    }
}

/// Older materials and the walls that hide what is behind them.
fn looks(scene: &mut String, job: &Job, models: &[Model], batches: &[Batch], zones: &[Zone]) {
    if let Some(text) = finishes(job, models) {
        writeln!(scene, "finishes = {text}").unwrap();
    }
    if let Some(faces) = super::rooms::occluders(job, models, batches, zones) {
        writeln!(scene, "occluders = {faces}").unwrap();
    }
}

fn boxes(scene: &mut String, models: &[Model], used: impl Fn(usize) -> bool) {
    for (i, m) in models.iter().enumerate().filter(|(i, _)| used(*i)) {
        for (j, b) in m.boxes.iter().enumerate() {
            if m.ramp {
                let id = format!("B{i}_{j}");
                let shape = if m.wind { b.wind(&id) } else { b.ramp(&id) };
                writeln!(scene, "\n{shape}").unwrap();
                continue;
            }
            if m.hull {
                let shape = b.hull(&format!("B{i}_{j}"), &m.source);
                writeln!(scene, "\n{shape}").unwrap();
                continue;
            }
            if b.slope != 0. {
                writeln!(scene, "\n{}", b.sheared(&format!("B{i}_{j}"))).unwrap();
                continue;
            }
            writeln!(
                scene,
                "\n[sub_resource type=\"BoxShape3D\" id=\"B{i}_{j}\"]\nsize = {}",
                godot_size(b.shape().1)
            )
            .unwrap();
        }
    }
}

/// The script of doors, lamps and other things to use.
const USE: &str = "[ext_resource type=\"Script\" path=\"use.gd\" id=\"8_use\"]\n";

/// Collision heights of a model: resource, middle and scale.
type Fields = std::collections::BTreeMap<usize, Vec<(String, Vec3, f64)>>;

/// Shapes below the node `parent`, or below the root of the scene. `split`
/// gives every chunk a body of its own.
fn bodies(
    scene: &mut String,
    models: &[Model],
    batches: &[Batch],
    fields: &Fields,
    split: bool,
    parent: Option<&str>,
) {
    let base = parent.map_or(String::new(), |p| format!("{p}/"));
    let mut bodies = std::collections::BTreeSet::new();
    let mut count = 0;
    for (cell, inst) in batches
        .iter()
        .flat_map(|b| b.items.iter().map(|p| (b.cell, p)))
    {
        let i = inst.model;
        let m = &models[i];
        let mut body = parent.unwrap_or(".").to_owned();
        if split && (!m.boxes.is_empty() || fields.contains_key(&i)) {
            let name = format!("Chunk_{}_{}", cell[0], cell[1]);
            if bodies.insert(cell) {
                writeln!(
                    scene,
                    "\n[node name=\"{name}\" type=\"StaticBody3D\" parent=\"{body}\"]"
                )
                .unwrap();
            }
            body = format!("{base}{name}");
        }
        let mut add = |id: String, center, step: f64| {
            let scale = inst.scale as f64 * step;
            writeln!(
                scene,
                r#"
[node name="Shape{count}" type="CollisionShape3D" parent="{body}"]
position = {}
rotation = Vector3(0,{},0)
scale = Vector3({scale},{scale},{scale})
shape = SubResource("{id}")"#,
                godot_vec(inst.transform(center)),
                (inst.yaw as f64).to_radians()
            )
            .unwrap();
            count += 1;
        };
        for (j, b) in m.boxes.iter().enumerate() {
            add(format!("B{i}_{j}"), b.shape().0, 1.);
        }
        for (id, center, step) in fields.get(&i).into_iter().flatten() {
            add(id.clone(), *center, *step);
        }
    }
}

/// Further contents of a scene: figures, the ground, rooms, lamps, houses in
/// the distance, the side of a tile with the simple forms for tiles, and
/// places for the game.
type Extras<'a> = (
    Option<&'a Actors>,
    Option<&'a super::ground::Ground>,
    (&'a [Zone], &'a [Fallen]),
    &'a super::lamps::Lamps,
    &'a super::far::Far,
    Option<(f64, Option<&'a super::afar::Afar>)>,
    Option<&'a super::marks::Marks>,
);

pub(super) fn save(
    dir: &Path,
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    write_script: bool,
    staged: Option<(&theo_render::Look, Bounds)>,
    (actors, dressed, (zones, fallen), lamps, far, tiles, marks): Extras<'_>,
) -> Result<Vec<String>> {
    // Doors, lids and flames get nodes of their own.
    let used = super::usable::apart(job, batches, far, lamps);
    let (batches, far, things) = used
        .as_ref()
        .map_or((batches, far, &[][..]), |(b, f, t)| (&b[..], f, &t[..]));
    let apart = tiles.is_some_and(|_| !land(job, models, batches).is_empty());
    let parted = tiles.map(|(side, _)| {
        let parts = tiles::split(job, models, batches, far, things, side);
        (side, parts)
    });
    let whole = batches;
    let (batches, far) = parted.as_ref().map_or((batches, far), |(_, (rest, _))| {
        (&rest.batches[..], &rest.far)
    });
    if !things.is_empty() {
        fs::write(dir.join("use.gd"), include_str!("godot/use.gd"))?;
    }
    let mut files: Vec<_> = (things.iter().take(1))
        .map(|_| "use.gd".to_owned())
        .collect();
    let things = if tiles.is_some() { &[][..] } else { things };
    let details = surface::details(job, models);
    let streamed = parted
        .as_ref()
        .map(|(side, (_, parts))| {
            let more = (lamps, &details, tiles.and_then(|t| t.1));
            tiles::save(dir, job, models, zones, parts, *side, more)
        })
        .transpose()?;
    let soils = ground::Soils::new(job, dressed);
    if let Some(s) = &soils {
        s.save(dir)?;
    }
    if actors.is_some() {
        if !dir.join("actors.glb").is_file() {
            return Err(crate::script::error(crate::script::OLD_RUNTIME));
        }
        fs::write(dir.join("actors.gd"), include_str!("actors.gd"))?;
    }
    // Tiles bring the shapes of their models.
    let here: std::collections::BTreeSet<_> = batches.iter().map(|b| b.model).collect();
    let solid = |i: usize| tiles.is_none() || here.contains(&i);
    let shapes: usize = models
        .iter()
        .enumerate()
        .filter(|(i, _)| solid(*i))
        .map(|(_, m)| m.boxes.len() + m.terrain.as_ref().map_or(0, |h| h.count()))
        .sum();
    let mut scene = String::new();
    let distant = dir.join("far.glb").is_file();
    let water = staged.is_some() && studio::water(job);
    let live = water::Water::new(job);
    let whole_far = windows::any(far);
    let pretend = whole_far
        || (parted.as_ref()).is_some_and(|(_, (_, p))| p.values().any(|p| windows::any(&p.far)));
    let extra = live.resource_count()
        + usize::from(details.is_some())
        + usize::from(pretend)
        + usize::from(staged.is_some())
        + 2 * usize::from(water)
        + 2 * usize::from(actors.is_some())
        + usize::from(!lamps.is_empty())
        + usize::from(streamed.is_some())
        + 2 * usize::from(distant)
        + marks.map_or(0, marks::count)
        + usize::from(!things.is_empty())
        + soils.as_ref().map_or(0, |s| s.steps());
    writeln!(
        scene,
        "[gd_scene load_steps={} format=3]\n",
        shapes + 3 + extra
    )
    .unwrap();
    writeln!(
        scene,
        r#"[ext_resource type="Script" path="world.gd" id="1_script"]
[ext_resource type="PackedScene" path="{}" id="2_mesh"]"#,
        if apart { "land.glb" } else { "library.glb" }
    )
    .unwrap();
    if actors.is_some() {
        scene.push_str(
            "[ext_resource type=\"PackedScene\" path=\"actors.glb\" id=\"3_actors\"]\n\
             [ext_resource type=\"Script\" path=\"actors.gd\" id=\"4_actors\"]\n",
        );
    }
    if streamed.is_some() {
        scene.push_str("[ext_resource type=\"Script\" path=\"stream.gd\" id=\"6_stream\"]\n");
    }
    if !things.is_empty() {
        scene.push_str(USE);
    }
    if distant {
        scene.push_str(
            "[ext_resource type=\"PackedScene\" path=\"far.glb\" id=\"8_far\"]\n\
             [ext_resource type=\"Shader\" path=\"far.gdshader\" id=\"9_paint\"]\n",
        );
    }
    if let Some(s) = &soils {
        s.external(&mut scene);
        s.materials(&mut scene);
    }
    if let Some(v) = &details {
        surface::resource(&mut scene, v);
    }
    if pretend {
        windows::resource(&mut scene);
    }
    if let Some((look, _)) = staged {
        studio::resources(&mut scene, look, water);
    }
    live.resources(&mut scene, staged.map(|(look, _)| look));
    if !lamps.is_empty() {
        lamps.resource(&mut scene);
    }
    if let Some(m) = marks {
        marks::resources(&mut scene, m);
    }
    boxes(&mut scene, models, solid);
    let mut fields = std::collections::BTreeMap::new();
    let blades = soils.as_ref().is_some_and(|s| s.blades());
    let grounds: Vec<_> = (models.iter().enumerate())
        .filter_map(|(i, m)| Some((i, m.terrain.as_ref()?)))
        .collect();
    // Most of the text are heights.
    let write = |_, (i, h): (usize, &HeightField)| {
        let mut text = String::new();
        let shapes = h.shapes(&mut text, &format!("H{i}"), blades);
        Ok::<_, crate::Diagnostic>((i, text, shapes))
    };
    let made = theo_geom::try_parts(grounds.into_iter(), usize::MAX, |_| 1, write)?;
    for (i, text, shapes) in made {
        scene.push_str(&text);
        fields.insert(i, shapes);
    }
    placed(&mut scene, job, models, batches, far, lamps);
    if pretend && !whole_far {
        scene.push_str("room = SubResource(\"Room\")\n");
    }
    if let Some(at) = job.origin.filter(|at| *at != [0.; 2]) {
        writeln!(scene, "origin = {}", ground::shift(at)).unwrap();
    }
    if tiles.is_some() {
        // Read by `theo join`.
        let all = whole.iter().map(|b| b.bounds).reduce(Bounds::union);
        let b = all.expect("a scene is never empty");
        let size = b.max - b.min;
        writeln!(
            scene,
            "metadata/extent = Rect2({}, {}, {}, {})",
            b.min.x, -b.max.y, size.x, size.y
        )
        .unwrap();
    }
    looks(&mut scene, job, models, batches, zones);
    live.properties(&mut scene);
    if let Some(s) = &soils {
        s.property(&mut scene);
    }
    if let Some(v) = details {
        writeln!(scene, "details = {v}\nsurface = SubResource(\"Surface\")").unwrap();
    }
    if let Some((look, bounds)) = staged {
        studio::nodes(&mut scene, job, look, bounds, water);
    }
    if let Some(s) = &soils {
        s.node(&mut scene);
    }
    if shapes > 0 {
        // Large buildings get one body per chunk. A single body with
        // thousands of shapes makes every step of a player slower.
        let split = !zones.is_empty();
        let kind = if split { "Node3D" } else { "StaticBody3D" };
        writeln!(
            scene,
            "\n[node name=\"Collision\" type=\"{kind}\" parent=\".\"]"
        )
        .unwrap();
        bodies(
            &mut scene,
            models,
            batches,
            &fields,
            split,
            Some("Collision"),
        );
    }
    if !things.is_empty() {
        super::usable::nodes(&mut scene, job, models, things);
    }
    live.nodes(&mut scene);
    if !lamps.is_empty() {
        lamps.nodes(&mut scene, job, models);
    }
    if let Some(actors) = actors {
        actors.node(&mut scene);
    }
    places(&mut scene, zones, fallen);
    if let Some(m) = marks {
        marks::nodes(&mut scene, m);
    }
    if let Some((_, node)) = &streamed {
        scene.push_str(node);
    }
    fs::write(dir.join("world.tscn"), scene)?;
    if write_script {
        fs::write(dir.join("world.gd"), include_str!("world.gd"))?;
    }
    files.extend(streamed.map_or(vec![], |(names, _)| names));
    files.extend(soils.iter().flat_map(|s| s.files()).map(str::to_owned));
    Ok(files)
}

/// Fields and the ground below them. A field lies a hand above the ground, so
/// both keep their form in the distance.
fn dense(job: &Job, models: &[Model], batches: &[Batch]) -> Vec<usize> {
    let of = |start: &'static str| {
        let all = batches.iter().flat_map(|b| &b.items);
        all.filter(move |p| job.prototypes[p.model].id.starts_with(start))
            .filter_map(|p| Some((p.model, p.bounds(models[p.model].bounds).ok()?)))
    };
    let fields: Vec<_> = of("ThField").collect();
    let meets = |a: &Bounds, b: &Bounds| {
        a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
    };
    let ground = of("@").filter(|(_, g)| fields.iter().any(|(_, f)| meets(f, g)));
    let all: std::collections::BTreeSet<_> = fields
        .iter()
        .map(|f| f.0)
        .chain(ground.map(|g| g.0))
        .collect();
    all.into_iter().collect()
}
