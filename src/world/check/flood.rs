//! Water of the open country that stands in a room: a hall dug into a beach, a
//! cave in the way of a stream. Basins of a room itself stand on its floor.
use super::*;

/// The water has to reach this far above the floor.
const DEEP: f64 = 0.05;

/// Points of a floor about a metre apart, half a metre before the walls.
fn floor(r: &Zone) -> impl Iterator<Item = Vec3> + '_ {
    let half = [r.size.x, r.size.y].map(|v| (0.5 * v - 0.5).max(0.));
    let n = half.map(|h| (2. * h).ceil().clamp(1., 60.) as i32);
    let at = move |k: usize, i: i32| half[k] * (2. * f64::from(i) / f64::from(n[k]) - 1.);
    let all = (0..=n[1]).flat_map(move |j| (0..=n[0]).map(move |i| [at(0, i), at(1, j)]));
    all.filter(|p| r.round(*p)).map(|[x, y]| r.point(x, y, 0.))
}

pub(super) fn inspect(scene: &Scene<'_>, rooms: &[Zone]) -> Vec<Finding> {
    let water = &scene.input.job.water;
    let still = scene.items.iter().find(|i| scene.name(i) == "ThMarsh");
    if still.is_none() && water.is_empty() {
        return vec![];
    }
    let mut list = vec![];
    for r in rooms {
        // Doors have no size.
        if r.size.min_element() < 1. {
            continue;
        }
        // The surface may lie above the ceiling, its water still fills the room.
        let within = |bed: f64, top: f64| top > r.at.z + DEEP && bed < r.at.z + r.size.z - DEEP;
        for plan in water.0.iter().filter(|p| p.basin.raised == 0.) {
            let b = &plan.basin;
            let level = |p: Vec3| {
                let q = plan.local(p.x, p.y);
                let s = plan.spot(q);
                let [bed, top] = [plan.bed(q, s), s.level - b.drop].map(|z| b.at[2] + z);
                (s.inside > 0. && within(bed, top)).then_some(top)
            };
            if let Some((p, z)) = floor(r).find_map(|p| Some((p, level(p)?))) {
                list.push(found(r, p, z, &b.water));
            }
        }
        // The sheet of a swamp ends at cellars, so look for the sheet itself.
        let Some(sheet) = still.filter(|i| within(i.bounds.min.z, i.bounds.max.z)) else {
            continue;
        };
        let top = sheet.bounds.max.z;
        let hit = |p: &Vec3| {
            let from = Vec3::new(p.x, p.y, top + 0.01);
            let hit = scene.probe.cast_within(from, -Vec3::Z, 0.02);
            hit.is_some_and(|c| std::ptr::eq(scene.item(c.object_id), sheet))
        };
        if let Some(p) = floor(r).find(hit) {
            list.push(found(r, p, top, "ThMarsh"));
        }
    }
    list
}
fn found(r: &Zone, p: Vec3, z: f64, water: &str) -> Finding {
    let z = z.min(r.at.z + r.size.z);
    let deep = say(z - r.at.z);
    let what = if water.ends_with("Lava") {
        "lava"
    } else {
        "water"
    };
    let fix = format!(
        "{what} stands up to {deep} m above the floor of {}, move one of them with at= or raise the room",
        r.name
    );
    Finding {
        model: water.to_owned(),
        room: r.name.clone(),
        size: vec![deep],
        ..Finding::new("flooded", Vec3::new(p.x, p.y, z), r.line, fix)
    }
}
