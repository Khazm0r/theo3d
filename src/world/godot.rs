//! The scene embeds the compact numerical data. No JSON or binary file
//! inclusion rules are required when the Godot project itself is exported.
mod studio;
use super::{Batch, Bounds, Job, Model, Path, Result, fs, json, point};
use crate::game::collision::{godot_size, godot_vec};
use std::fmt::Write as _;

pub(super) fn save(
    dir: &Path,
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    write_script: bool,
    staged: Option<(&theo_render::Look, Bounds)>,
) -> Result<()> {
    let shapes: usize = models
        .iter()
        .map(|m| m.boxes.len() + usize::from(m.terrain.is_some()))
        .sum();
    let mut scene = String::new();
    let water = staged.is_some() && studio::water(job);
    let extra = usize::from(staged.is_some()) + 2 * usize::from(water);
    writeln!(
        scene,
        "[gd_scene load_steps={} format=3]\n",
        shapes + 3 + extra
    )
    .unwrap();
    writeln!(
        scene,
        r#"[ext_resource type="Script" path="world.gd" id="1_script"]
[ext_resource type="PackedScene" path="library.glb" id="2_mesh"]"#
    )
    .unwrap();
    if let Some((look, _)) = staged {
        studio::resources(&mut scene, look, water);
    }
    for (i, m) in models.iter().enumerate() {
        for (j, b) in m.boxes.iter().enumerate() {
            writeln!(
                scene,
                "\n[sub_resource type=\"BoxShape3D\" id=\"B{i}_{j}\"]\nsize = {}",
                godot_size(b.shape().1)
            )
            .unwrap();
        }
        if let Some(h) = &m.terrain {
            h.resource(&mut scene, &format!("H{i}"));
        }
    }
    let levels: Vec<_> = models
        .iter()
        .map(|m| m.levels.iter().map(|l| l.distance).collect::<Vec<_>>())
        .collect();
    let groups: Vec<_> = batches
        .iter()
        .map(|b| {
            let [x, y, z] = b.center;
            json!([b.model, b.first, b.items.len(), x, z, -y, b.radius])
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
    if let Some((look, bounds)) = staged {
        studio::nodes(&mut scene, job, look, bounds, water);
    }
    if shapes > 0 {
        scene.push_str("\n[node name=\"Collision\" type=\"StaticBody3D\" parent=\".\"]\n");
        let mut count = 0;
        for inst in batches.iter().flat_map(|b| &b.items) {
            let i = inst.model;
            let m = &models[i];
            let mut add = |id: String, center, step: f64| {
                let scale = inst.scale as f64 * step;
                writeln!(
                    scene,
                    r#"
[node name="Shape{count}" type="CollisionShape3D" parent="Collision"]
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
            if let Some(h) = &m.terrain {
                add(format!("H{i}"), h.center, h.step);
            }
        }
    }
    fs::write(dir.join("world.tscn"), scene)?;
    if write_script {
        fs::write(dir.join("world.gd"), include_str!("world.gd"))?;
    }
    Ok(())
}
