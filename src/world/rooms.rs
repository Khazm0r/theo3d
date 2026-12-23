//! Rooms as the engine sees them: which placements belong to one room, and
//! the large flat faces that hide what lies behind them.
use super::{Batch, Instance, Job, Model, Value, Zone, json};
use theo_geom::Vec3;

/// Metres around a room that still belong to it, about half a wall.
const EDGE: f64 = 0.7;
/// Square metres of a triangle that hides something, triangles per model
/// and in the whole scene.
const FACE: f64 = 0.4;
const MODEL: usize = 32;
const SCENE: usize = 40_000;

/// Number of the room around the middle of a placement.
pub(super) fn room(zones: &[Zone], p: Vec3) -> Option<usize> {
    within(zones, p, EDGE)
}
fn within(zones: &[Zone], p: Vec3, edge: f64) -> Option<usize> {
    zones.iter().position(|z| {
        let d = p - z.at;
        let (s, c) = libm::sincos(z.yaw.to_radians());
        let [x, y] = [c * d.x + s * d.y, c * d.y - s * d.x];
        // Doors have markers without a size.
        z.size.min_element() > 1.
            && x.abs() < 0.5 * z.size.x + edge
            && y.abs() < 0.5 * z.size.y + edge
            && d.z > -edge
            && d.z < z.size.z + edge
    })
}

/// Batches that lie completely between the walls of a room.
pub(super) fn indoor(models: &[Model], batches: &[Batch], zones: &[Zone]) -> Vec<usize> {
    let inside = |b: &Batch| {
        let box_ = models[b.model].bounds;
        let corner = |k: usize| {
            let pick = |i: usize| {
                if k >> i & 1 == 0 {
                    box_.min[i]
                } else {
                    box_.max[i]
                }
            };
            Vec3::new(pick(0), pick(1), pick(2))
        };
        b.items
            .iter()
            .all(|p| (0..8).all(|k| within(zones, p.transform(corner(k)), 0.15).is_some()))
    };
    let all = batches.iter().enumerate();
    all.filter(|(_, b)| !zones.is_empty() && inside(b))
        .map(|(i, _)| i)
        .collect()
}

/// Nine numbers per triangle and model, in axes of the engine. They are real
/// faces of opaque parts, so nothing seen through a door or window is hidden.
pub(super) fn occluders(
    job: &Job,
    models: &[Model],
    batches: &[Batch],
    zones: &[Zone],
) -> Option<Value> {
    if zones.is_empty() {
        return None;
    }
    let mut counts = vec![0; models.len()];
    let mut inside = vec![false; models.len()];
    for b in batches {
        counts[b.model] += b.items.len();
        let middle = |p: &Instance| {
            p.transform(0.5 * (models[b.model].bounds.min + models[b.model].bounds.max))
        };
        inside[b.model] |= b.items.iter().any(|p| room(zones, middle(p)).is_some());
    }
    let mut left = SCENE;
    let mut all = serde_json::Map::new();
    for (i, m) in models.iter().enumerate() {
        let id = &job.prototypes.get(i).map_or("", |p| p.id.as_str());
        // A game may open the leaves of a gate.
        if !inside[i] || m.terrain.is_some() || id.contains("Gate") {
            continue;
        }
        let look = job.prototypes[i].look.as_ref();
        let clear = |part: &str| {
            look.is_some_and(|l| {
                l.materials.iter().any(|m| {
                    m.transmission.is_some()
                        && m.parts.iter().flatten().any(|s| {
                            s == part || s.strip_suffix('*').is_some_and(|s| part.starts_with(s))
                        })
                })
            })
        };
        let mut faces = vec![];
        for part in m.source.parts() {
            if clear(&part.id) {
                continue;
            }
            let mesh = part.solid.mesh();
            for t in &mesh.triangles {
                let q = t.map(|k| mesh.vertices[k as usize]);
                let edges = [q[1] - q[0], q[2] - q[1], q[0] - q[2]];
                let area = 0.5 * edges[0].cross(edges[1]).length();
                let long = edges.iter().fold(0., |m: f64, e| m.max(e.length()));
                // Thin strips cost a ray query and hide nothing.
                if area >= FACE && 2. * area / long > 0.3 {
                    faces.push((area, q));
                }
            }
        }
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        faces.truncate(MODEL);
        let cost = faces.len() * counts[i];
        if cost == 0 || cost > left {
            continue;
        }
        left -= cost;
        let cut = |v: f64| (v * 1000.).round() / 1000.;
        let list: Vec<f64> = faces
            .iter()
            .flat_map(|(_, q)| q.iter().flat_map(|v| [cut(v.x), cut(v.z), cut(-v.y)]))
            .collect();
        all.insert(i.to_string(), json!(list));
    }
    (!all.is_empty()).then_some(Value::Object(all))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_turned_room_keeps_its_own_things() {
        let zone = |x: f64, yaw: f64| Zone {
            group: "B".into(),
            name: "R".into(),
            at: Vec3::new(x, 0., 0.),
            size: Vec3::new(10., 4., 3.),
            yaw,
            line: 0,
        };
        let zones = [zone(0., 90.), zone(20., 0.)];
        let at = |x, y, z| room(&zones, Vec3::new(x, y, z));
        assert_eq!(at(0., 4.5, 1.), Some(0));
        assert_eq!(at(4.5, 0., 1.), None);
        assert_eq!(at(24.5, 0., 1.), Some(1));
        assert_eq!(at(0., 0., 5.), None);
    }
}
