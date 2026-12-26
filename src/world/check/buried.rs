//! Plants and stones that the ground hides, and trees that hang above it. A
//! line that scatters over hills without `snap=true` leaves them all at one
//! height. Other things are looked at one by one in things.rs.
use super::*;
use crate::script::build::Nature;

/// Metres below which a plant may stand lower or higher.
const LOOSE: f64 = 0.3;
/// Wider things are a part of the country.
const WIDE: f64 = 60.;

pub(super) fn inspect(scene: &Scene<'_>, rooms: &[Zone]) -> Vec<Finding> {
    let input = scene.input;
    let mut things = BTreeMap::<usize, (&Item<'_>, Bounds)>::new();
    for i in &scene.items {
        if i.built || i.frame || i.ground {
            continue;
        }
        // The catalog knows where it puts its own, as stones on lava.
        let id = &input.job.prototypes[i.place.model].id;
        let kind = |k| mostly(input, i, k);
        if id.starts_with("Th") || !kind(Nature::Soft) && !kind(Nature::Stone) {
            continue;
        }
        let all = things.entry(i.group).or_insert((i, i.bounds));
        all.1 = all.1.union(i.bounds);
    }
    let list: Vec<_> = things.into_values().collect();
    let look = |(item, bounds): &(&Item<'_>, Bounds)| {
        let size = bounds.max - bounds.min;
        if size.x.max(size.y) > WIDE {
            return None;
        }
        let at = point(item.place.at);
        let ground = input.job.floor(at.x, at.y)?;
        let (below, tall) = (ground - bounds.min.z, size.z);
        // Roots, stones and turf may sink in on purpose, trunks do not.
        let upright =
            tall > 1. && tall > 0.8 * size.x.max(size.y) && mostly(input, item, Nature::Soft);
        let most = if upright { 0.5 * tall } else { tall };
        let hidden = below > most.max(LOOSE);
        let above = -below;
        let loose = upright && above > LOOSE + 0.1 * tall;
        if !hidden && !loose {
            return None;
        }
        // Cellars and dungeons lie in the ground.
        let mid = (bounds.min + bounds.max) * 0.5;
        if rooms.iter().any(|r| r.holds(mid, 0.5) || r.holds(at, 0.5)) {
            return None;
        }
        // One line for all variants.
        let mut model = scene.name(item);
        if let Some(cut) = model.rfind("__v") {
            model.truncate(cut);
        }
        let (why, gap, fix) = if hidden {
            // Every corner has to be hidden, a slope may show some of it.
            let ends = [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)];
            let deep = ends.iter().all(|(u, v)| {
                let p = bounds.min + size * Vec3::new(*u, *v, 0.);
                (input.job.floor(p.x, p.y)).is_none_or(|z| z - bounds.min.z > most)
            });
            if !deep {
                return None;
            }
            let how = if below >= tall { "lies" } else { "stands" };
            let fix = format!("{model} {how} {} m below the ground", say(below));
            ("buried", below, fix)
        } else {
            // It may stand on a wall, a roof or a deck.
            let from = at.with_z(bounds.min.z + 0.02);
            let hit = scene.other(from, -Vec3::Z, item.group, above + 1.)?;
            let gap = hit.0 - 0.02;
            if gap < LOOSE + 0.1 * tall {
                return None;
            }
            let fix = format!("{model} hangs {} m above the ground", say(gap));
            ("floating", gap, fix)
        };
        Some(Finding {
            model,
            size: vec![gap],
            ..Finding::new(why, at, item.line, format!("{fix}, add snap=true"))
        })
    };
    let made = theo_geom::try_parts(
        list.iter(),
        list.len() * 200,
        |_| 1,
        |_, t| Ok::<_, std::convert::Infallible>(look(t)),
    );
    let Ok(made) = made;
    made.into_iter().flatten().collect()
}
/// Whether something is mostly of a kind.
fn mostly(input: &Input<'_>, item: &Item<'_>, nature: Nature) -> bool {
    input.origins.get(item.place.model).is_some_and(|o| {
        let same = o.parts.iter().filter(|p| p.nature == nature);
        o.nature == nature || same.count() * 2 > o.parts.len()
    })
}
