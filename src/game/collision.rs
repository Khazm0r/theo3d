//! Deterministic greedy grouping of part bounds. Boxes are a conservative
//! collision approximation. They may close holes or overlap each other.
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use theo_geom::{Bounds, Primitive, Transform, Vec3};
use theo_io::{Format, Part, Scene};

#[derive(Debug)]
pub(crate) struct BoxGroup {
    pub bounds: Bounds,
    members: Vec<usize>,
}
fn volume(b: Bounds) -> f64 {
    let s = b.max - b.min;
    s.x * s.y * s.z
}
impl BoxGroup {
    pub fn shape(&self) -> (Vec3, Vec3) {
        let b = self.bounds;
        let c = ((b.min + b.max) * 0.5).as_vec3().as_dvec3();
        let half = (b.max - c).max(c - b.min);
        let size = (half * (2. + 4. * f32::EPSILON as f64))
            .as_vec3()
            .as_dvec3();
        (c, size)
    }
}
pub(crate) fn groups(scene: &Scene, count: usize) -> Vec<BoxGroup> {
    if count == 0 {
        return vec![];
    }
    let mut groups = scene
        .parts()
        .iter()
        .enumerate()
        .map(|(i, p)| BoxGroup {
            bounds: p.solid.metrics().bounds,
            members: vec![i],
        })
        .collect::<Vec<_>>();
    while groups.len() > count {
        let mut pick = (f64::INFINITY, 0, 1);
        for (i, p) in groups.iter().enumerate() {
            for (j, q) in groups.iter().enumerate().skip(i + 1) {
                let added = volume(p.bounds.union(q.bounds)) - volume(p.bounds) - volume(q.bounds);
                if added < pick.0 {
                    pick = (added, i, j);
                }
            }
        }
        let (_, i, j) = pick;
        let second = groups.remove(j);
        groups[i].bounds = groups[i].bounds.union(second.bounds);
        groups[i].members.extend(second.members);
    }
    groups
}

pub(super) fn write(scene: &Scene, groups: &[BoxGroup], dir: &Path) -> Result<Value> {
    let mut boxes = vec![];
    let mut parts = vec![];
    for (i, g) in groups.iter().enumerate() {
        let (center, size) = g.shape();
        let names = g
            .members
            .iter()
            .map(|&i| scene.parts()[i].id.as_str())
            .collect::<Vec<_>>();
        let solid = Primitive::Cuboid { size }
            .mesh()
            .and_then(|m| m.transformed(&[Transform::Translate(center)]))
            .and_then(|m| m.validate())
            .map_err(|e| Diagnostic::geometry(i, e))?;
        parts.push(Part {
            id: format!("Box{i}"),
            solid,
        });
        boxes.push(json!({"center":center.to_array(),"size":size.to_array(),"parts":names}));
    }
    if parts.is_empty() {
        return Ok(Value::Null);
    }
    let file = "collision.glb";
    let mesh = Scene::new(parts)?;
    let mut bytes = Vec::new();
    mesh.write(Format::Glb, &mut bytes)?;
    fs::write(dir.join(file), &bytes)?;
    Ok(
        json!({"type":"boxes","file":file,"file_bytes":bytes.len(),"triangles":mesh.size().triangles,"boxes":boxes}),
    )
}

pub(crate) fn godot_vec(v: Vec3) -> String {
    format!("Vector3({}, {}, {})", v.x, v.z, -v.y)
}
pub(crate) fn godot_size(v: Vec3) -> String {
    format!("Vector3({}, {}, {})", v.x, v.z, v.y)
}

pub(super) fn godot(
    dir: &Path,
    groups: &[BoxGroup],
    center: Vec3,
    distances: &[f64],
) -> Result<()> {
    let mut s = String::new();
    let n = distances.len() + 1;
    writeln!(
        s,
        "[gd_scene load_steps={} format=3]\n",
        n + groups.len() + 2
    )
    .unwrap();
    writeln!(
        s,
        "[ext_resource type=\"Script\" path=\"lod.gd\" id=\"1_script\"]"
    )
    .unwrap();
    for i in 0..n {
        writeln!(
            s,
            "[ext_resource type=\"PackedScene\" path=\"lod{i}.glb\" id=\"{}_lod\"]",
            i + 2
        )
        .unwrap();
    }
    for (i, g) in groups.iter().enumerate() {
        let (_, size) = g.shape();
        writeln!(
            s,
            "\n[sub_resource type=\"BoxShape3D\" id=\"Box_{i}\"]\nsize = {}",
            godot_size(size)
        )
        .unwrap();
    }
    let thresholds = distances
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(s,"\n[node name=\"TheoAsset\" type=\"Node3D\"]\nscript = ExtResource(\"1_script\")\ncenter = {}\ndistances = PackedFloat64Array({thresholds})",godot_vec(center)).unwrap();
    for i in 0..n {
        writeln!(
            s,
            "\n[node name=\"LOD{i}\" parent=\".\" instance=ExtResource(\"{}_lod\")]",
            i + 2
        )
        .unwrap();
        if i > 0 {
            s.push_str("visible = false\n");
        }
    }
    if !groups.is_empty() {
        writeln!(
            s,
            "\n[node name=\"Collision\" type=\"StaticBody3D\" parent=\".\"]"
        )
        .unwrap();
        for (i, g) in groups.iter().enumerate() {
            let (pos, _) = g.shape();
            writeln!(s,"\n[node name=\"Shape{i}\" type=\"CollisionShape3D\" parent=\"Collision\"]\nposition = {}\nshape = SubResource(\"Box_{i}\")",godot_vec(pos)).unwrap();
        }
    }
    fs::write(dir.join("lod.gd"), include_str!("lod.gd"))?;
    fs::write(dir.join("asset.tscn"), s)?;
    Ok(())
}
