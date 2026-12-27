//! Pretended rooms behind the windows of distant buildings. Their simple
//! models have no contents and the lamps of the scene end before them, so
//! open windows would show dark holes. `room.gdshader` computes a wall, a
//! floor and some furniture from the direction of the view instead, in the
//! size, colours and light of the real room.
use super::{Value, json};
use crate::world::{far::Far, lamps::Lamps};
use std::fmt::Write as _;
use theo_geom::Vec3;

/// Whether the scene of these buildings needs the shader.
pub(super) fn any(far: &Far) -> bool {
    far.homes.iter().any(|h| !h.rooms.is_empty())
}

pub(super) fn resource(scene: &mut String) {
    let code = include_str!("room.gdshader").replace("\r\n", "\n");
    writeln!(
        scene,
        "\n[sub_resource type=\"Shader\" id=\"Room\"]\ncode = {}",
        json!(code)
    )
    .unwrap();
}

/// One row per room: its building, place, turn and size, then the lamp with
/// its reach and linear colour, the light of all others, a number that varies the
/// furniture, the colours of walls, floor and ceiling, and the number of walls
/// of a round room.
pub(super) fn rows(scene: &mut String, far: &Far, lamps: &Lamps) {
    if !any(far) {
        return;
    }
    writeln!(
        scene,
        "rooms = {}\nroom = SubResource(\"Room\")",
        json!(list(far, lamps, false))
    )
    .unwrap();
}

/// These rows, with places from the building or, `free` of it, in the scene.
pub(super) fn list(far: &Far, lamps: &Lamps, free: bool) -> Vec<Value> {
    let mut rows = vec![];
    for (i, home) in far.homes.iter().enumerate() {
        let (s, c) = libm::sincos(home.yaw.to_radians());
        for room in &home.rooms {
            let [x, y] = [room.at.x, room.at.y];
            let at = home.at + Vec3::new(c * x - s * y, s * x + c * y, room.at.z);
            let (rs, rc) = libm::sincos((home.yaw + room.turn).to_radians());
            let space = room.space();
            let local = |p: Vec3| {
                let d = p - at;
                Vec3::new(rc * d.x + rs * d.y, rc * d.y - rs * d.x, d.z)
            };
            let shine = lamps.room(|p| {
                let q = local(p);
                space.holds(q, 0.) && (0. ..room.size.z).contains(&q.z)
            });
            let (from, turn) = if free {
                (at, home.yaw + room.turn)
            } else {
                (room.at, room.turn)
            };
            let mut row = vec![from.x, from.z, -from.y, turn];
            row.extend([room.size.x, room.size.z, room.size.y]);
            if let Some(l) = shine {
                let p = local(l.at);
                let light = l.color.map(|v| linear(v) * l.energy);
                // Spread over all sides, as a share of the lamp.
                let [w, d, h] = [room.size.x, room.size.y, room.size.z];
                let area = 2. * (w * d + w * h + d * h);
                let rest = l.rest / l.energy * 4. * std::f64::consts::PI / area;
                row.extend([p.x, p.z, -p.y, l.range]);
                row.extend(light);
                row.push(rest.min(0.9));
            } else {
                row.extend([0.; 8]);
            }
            // Neighbours of the same kind differ, in tiles as in one scene.
            let place = (at.x * 13. + at.y * 7. + at.z * 3.).round() as i64;
            row.push(place.rem_euclid(32) as f64);
            row.extend(room.colors.iter().flatten().map(|v| f64::from(*v)));
            row.extend(room.sides.map(|n| n as f64));
            let row = row.iter().map(|v| json!((v * 1000.).round() / 1000. + 0.));
            rows.push(json!(
                std::iter::once(json!(i)).chain(row).collect::<Vec<_>>()
            ));
        }
    }
    rows
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        libm::pow((v + 0.055) / 1.055, 2.4)
    }
}
