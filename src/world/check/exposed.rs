//! Rooms below the ground that show above it: a dungeon under a castle whose
//! yard lies lower, a cellar that is wider than its house.
use super::*;
use crate::generate::plots::Plot;

/// Metres of a roof or wall above the ground that nobody misses.
const SHOWS: f64 = 0.1;
/// Beside the walls of a house stand its steps and plinth.
const BESIDE: f64 = 0.4;

/// Points of a room with its walls, about a metre apart.
fn points(r: &Zone) -> impl Iterator<Item = Vec3> + '_ {
    let half = [r.size.x, r.size.y].map(|v| 0.5 * v + 0.2);
    let n = half.map(|h| (2. * h).ceil().clamp(1., 60.) as i32);
    let at = move |k: usize, i: i32| half[k] * (2. * f64::from(i) / f64::from(n[k]) - 1.);
    (0..=n[1])
        .flat_map(move |j| (0..=n[0]).map(move |i| r.point(at(0, i), at(1, j), 0.)))
        .filter(|p| r.sides.is_none() || r.round(r.local(*p)))
}

pub(super) fn inspect(scene: &Scene<'_>, rooms: &[Zone]) -> Vec<Finding> {
    let job = scene.input.job;
    let plots = job.plots();
    let mut list = vec![];
    for r in rooms {
        let Some(own) = plots.iter().find(|p| p.name == r.group) else {
            continue;
        };
        if r.at.z > own.level - 1. {
            continue;
        }
        let near: Vec<&Plot> = plots
            .iter()
            .filter(|p| p.apart(r.at.x, r.at.y) < r.size.x + r.size.y)
            .collect();
        let frames = &scene.input.facts.frames;
        let lines = frames.iter().find(|[a, b]| (*a..=*b).contains(&r.line));
        let own = |i: &Item<'_>| lines.is_some_and(|[a, b]| (*a..=*b).contains(&i.line));
        // Floors of houses and stairs lie over the room there.
        let open = |p: &Vec3| !near.iter().any(|q| q.stands(p.x, p.y, BESIDE));
        let mut worst: Option<(f64, Vec3, String)> = None;
        for p in points(r).filter(open) {
            let Some(ground) = job.floor(p.x, p.y) else {
                continue;
            };
            // Its roof as it is built, seen from above.
            let top = r.at.z + r.size.z;
            let from = p.with_z(ground.max(top) + 2.);
            let roof = scene
                .probe
                .cast_within(from, -Vec3::Z, from.z - ground - SHOWS);
            let roof = roof.map(|c| (from.z - c.distance, scene.item(c.object_id)));
            // Rubble and steps around the gate stand on the ground.
            let deep = |i: &Item<'_>| i.bounds.min.z < ground - 0.5;
            let roof = roof.filter(|(z, i)| i.frame && own(i) && deep(i) && *z > top);
            let high = roof.as_ref().map_or(top, |h| h.0) - ground;
            if high > worst.as_ref().map_or(SHOWS, |w| w.0) {
                let model = roof.map_or(String::new(), |h| scene.name(h.1));
                worst = Some((high, p.with_z(ground), model));
            }
        }
        let Some((high, at, model)) = worst else {
            continue;
        };
        let high = say(high);
        let fix = format!(
            "{} of {} shows up to {high} m above the ground, move it with at= or lower it, or raise what stands beside it",
            r.name, r.group
        );
        list.push(Finding {
            model,
            room: r.name.clone(),
            size: vec![high],
            ..Finding::new("exposed", at, r.line, fix)
        });
    }
    list
}
