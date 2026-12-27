//! Where a walk through the finished scene should lead: to all rooms, along
//! all paths and down to each water. `tools/theo.py walk` follows it in a
//! game engine. Everything in metres and Z-up like the script.
use super::body::{Hall, PERSON};
use super::*;
use crate::generate::basin::{Kind, Plan as Water};

/// A water and some short ways from its bank down to the water.
#[derive(Clone)]
pub(crate) struct Shore {
    pub line: usize,
    pub ways: Vec<[[f64; 2]; 2]>,
}
impl Shore {
    pub fn new(line: usize, w: &Water) -> Self {
        let bank = w.basin.bank;
        let far = bank + 4.;
        let mut ways = vec![];
        let mut add = |edge: [f64; 2], out: [f64; 2]| {
            let long = out[0].hypot(out[1]).max(1e-9);
            let at = |d: f64| w.world([0, 1].map(|k| edge[k] + out[k] / long * d));
            ways.push([at(far), at(0.3)]);
        };
        match w.basin.kind {
            Kind::Lake => {
                for p in w.shore.iter().step_by(w.shore.len().div_ceil(8).max(1)) {
                    add(*p, *p);
                }
            }
            Kind::Sea => {
                for i in -3..=3 {
                    let x = f64::from(i) * w.basin.size[0].min(120.) / 8.;
                    add(w.beach(x, 0.), [0., -1.]);
                }
            }
            Kind::River => {
                for i in 1..=5 {
                    let s = &w.stations[i * (w.stations.len() - 1) / 6];
                    for side in [-1., 1.] {
                        let out = [-s.dir[1] * side, s.dir[0] * side];
                        add([0, 1].map(|k| s.at[k] + out[k] * s.half), out);
                    }
                }
            }
            // Its walls are upright.
            Kind::Canal => {}
        }
        Self { line, ways }
    }
}

fn neat(p: Vec3) -> [f64; 3] {
    p.to_array().map(|x| (x * 1000.).round() / 1000. + 0.)
}

pub(super) fn plan(scene: &Scene<'_>, rooms: &[Zone], closed: &[Fallen]) -> Value {
    let input = scene.input;
    let hall = Hall::new(input, ways::loose(scene, rooms));
    let mut legs = vec![];
    let stand = |r: &Zone| {
        // Beside the hole in its floor, where a person has got.
        let same = |c: &&Fallen| c.zone.group == r.group && c.zone.name == r.name;
        if let Some(at) = closed.iter().find(same).and_then(|c| c.stand) {
            return at;
        }
        let reach = 1f64.max(0.4 * r.size.x.min(r.size.y));
        hall.stand(r.at, reach, PERSON).unwrap_or(r.at)
    };
    let goal = |r: &Zone| {
        json!({"name":r.name,"line":r.line,"at":neat(r.at),"size":neat(r.size),
            "yaw":r.yaw,"stand":neat(stand(r))})
    };
    let mut groups: Vec<&str> = input.zones.iter().map(|z| z.group.as_str()).collect();
    groups.dedup();
    for name in groups {
        let all = input.zones.iter().filter(|z| z.group == name);
        let door = all.clone().find(|z| z.name == "entrance");
        let goals: Vec<_> = all.filter(|z| z.name != "entrance").collect();
        let Some(first) = door.or(goals.first().copied()) else {
            continue;
        };
        // Nobody has to go where the stairs of a ruin have fallen.
        let gone = closed.iter().filter(|c| c.stand.is_none());
        let gone: Vec<_> = gone.map(|c| (&c.zone.group, &c.zone.name)).collect();
        let lost = |z: &&&Zone| gone.contains(&(&z.group, &z.name));
        let (shut, goals): (Vec<_>, Vec<_>) = goals.iter().partition(lost);
        let goals: Vec<_> = goals.into_iter().map(&goal).collect();
        let mut leg = json!({"kind":"rooms","name":name,"line":first.line,
            "start":neat(stand(first)),"goals":goals});
        if !shut.is_empty() {
            leg["closed"] = shut.into_iter().map(&goal).collect();
        }
        legs.push(leg);
    }
    for r in rooms.iter().filter(|r| r.group.is_empty()) {
        // From one end to the other.
        let [front, back] = [("front", -0.35), ("back", 0.35)].map(|(name, y)| Zone {
            name: format!("{} {name}", r.name),
            at: r.point(0., y * r.size.y, 0.),
            size: Vec3::new(0.8 * r.size.x, 0.25 * r.size.y, r.size.z),
            sides: None,
            ..r.clone()
        });
        let goals = [goal(&front), goal(&back)];
        legs.push(json!({"kind":"rooms","name":r.name,"line":r.line,
            "start":neat(stand(&front)),"goals":goals}));
    }
    // Along the ground below the sky, not through a cellar.
    // Steps before a raised house lead on from the last point.
    let floor = |p: [f64; 2], last: f64| {
        let land = hall.land_at(p)?;
        let from = Vec3::new(p[0], p[1], (land + 1.).max(last + 0.6));
        Some(from.with_z(hall.ground(from, 3., true)?))
    };
    let along = |list: &[[f64; 2]]| -> Vec<[f64; 3]> {
        let mut points: Vec<[f64; 3]> = vec![];
        for pair in list.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.5).ceil().max(1.) as usize;
            for i in usize::from(!points.is_empty())..=n {
                let t = i as f64 / n as f64;
                let at = [0, 1].map(|k| a[k] + t * (b[k] - a[k]));
                let last = points.last().map_or(f64::NEG_INFINITY, |p| p[2]);
                points.extend(floor(at, last).map(neat));
            }
        }
        points
    };
    for (i, w) in input.facts.ways.iter().enumerate() {
        let points = along(&w.points);
        if points.len() > 1 {
            legs.push(
                json!({"kind":"path","name":format!("path {}", i + 1),"line":w.line,
                "width":w.width,"ways":[points]}),
            );
        }
    }
    for (i, s) in input.facts.shores.iter().enumerate() {
        let ways: Vec<_> = s.ways.iter().map(|w| along(w)).collect();
        let ways: Vec<_> = ways.into_iter().filter(|w| w.len() > 1).collect();
        if !ways.is_empty() {
            legs.push(
                json!({"kind":"shore","name":format!("water {}", i + 1),"line":s.line,
                "width":1.,"ways":ways}),
            );
        }
    }
    json!({"view":neat(point(input.job.view)),"legs":legs,
        "lamps":input.flames.iter().map(|f| neat(f.0)).collect::<Vec<_>>()})
}
