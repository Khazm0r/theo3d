//! Marks as `Marker3D` and routes as `Path3D`, below the node `Marks`. They
//! are a few lines, so they stay in the main scene when it has tiles.
use super::{godot_vec, json};
use crate::world::marks::{Kind, Marks, Route};
use std::fmt::Write as _;

pub(super) fn count(marks: &Marks) -> usize {
    marks.routes.len()
}

/// A curve has a point, its tangents and the first point again at the end of
/// a round, so that it closes in every version of the engine.
fn curve(scene: &mut String, r: &Route, id: usize) {
    let ring = r.closed.then_some(0);
    let mut numbers = vec![];
    for i in (0..r.points.len()).chain(ring) {
        let (p, bend) = (r.points[i], r.bends[i]);
        for v in [-bend, bend, p] {
            // Whole tenths of a millimetre.
            let v = [v.x, v.z, -v.y].map(|x| (x * 1e4).round() / 1e4 + 0.);
            numbers.extend(v.map(|x| x.to_string()));
        }
    }
    let n = numbers.len() / 9;
    writeln!(
        scene,
        "\n[sub_resource type=\"Curve3D\" id=\"Route{id}\"]\n_data = {{\n\"points\": PackedVector3Array({}),\n\"tilts\": PackedFloat32Array({})\n}}\npoint_count = {n}",
        numbers.join(", "),
        vec!["0"; n].join(", ")
    )
    .unwrap();
}
pub(super) fn resources(scene: &mut String, marks: &Marks) {
    for (i, r) in marks.routes.iter().enumerate() {
        curve(scene, r, i);
    }
}

fn data(scene: &mut String, key: &str, text: &str) {
    if !text.is_empty() {
        writeln!(scene, "metadata/{key} = {}", json!(text)).unwrap();
    }
}

pub(super) fn nodes(scene: &mut String, marks: &Marks) {
    if marks.list.is_empty() && marks.routes.is_empty() {
        return;
    }
    scene.push_str("\n[node name=\"Marks\" type=\"Node3D\" parent=\".\"]\n");
    for kind in Kind::ALL {
        for m in marks.list.iter().filter(|m| m.kind == kind) {
            writeln!(
                scene,
                "\n[node name=\"{}\" type=\"Marker3D\" parent=\"Marks\" groups=[\"theo_marks\", \"theo_{}\"]]\nposition = {}\nrotation = Vector3(0, {}, 0)\nmetadata/kind = \"{}\"\nmetadata/difficulty = {:?}",
                m.name,
                kind.name(),
                godot_vec(m.at),
                m.yaw.to_radians(),
                kind.name(),
                m.difficulty
            )
            .unwrap();
            data(scene, "building", &m.building);
            data(scene, "room", &m.room);
            data(scene, "site", &m.site);
            data(scene, "camp", m.camp.as_deref().unwrap_or(""));
            data(scene, "route", m.route.as_deref().unwrap_or(""));
        }
    }
    for (i, r) in marks.routes.iter().enumerate() {
        writeln!(
            scene,
            "\n[node name=\"{}\" type=\"Path3D\" parent=\"Marks\" groups=[\"theo_marks\", \"theo_route\"]]\ncurve = SubResource(\"Route{i}\")\nmetadata/kind = \"route\"\nmetadata/around = \"{}\"\nmetadata/closed = {}\nmetadata/difficulty = {:?}\nmetadata/waits = {}",
            r.name,
            r.around,
            r.closed,
            r.difficulty,
            waits(r)
        )
        .unwrap();
        data(scene, "enemy", r.enemy.as_deref().unwrap_or(""));
    }
}
/// Number of the point and seconds for each stop, as whole and broken numbers.
fn waits(r: &Route) -> String {
    let all: Vec<_> = r
        .waits
        .iter()
        .map(|(i, s)| format!("[{i}, {s:?}]"))
        .collect();
    format!("[{}]", all.join(", "))
}
