//! `plan` records the size an author reads from a concept before modelling.
//! `gauge` ties a model to a size everybody knows, such as a door.
use super::{Result, error, words::*};
use crate::world::plan::{Gauge, Plan};
use theo_geom::Vec3;

const LONGEST: f64 = 10_000.;
const GAUGES: usize = 32;
/// Usual heights in metres. Anything special gets explicit numbers instead.
const KNOWN: [(&str, f64, f64); 14] = [
    ("person", 1.4, 2.1),
    ("door", 1.9, 3.),
    ("gate", 2.4, 12.),
    ("window", 0.5, 3.),
    ("storey", 2.3, 5.),
    ("step", 0.12, 0.22),
    ("railing", 0.8, 1.3),
    ("table", 0.6, 0.95),
    ("chair", 0.7, 1.4),
    ("bench", 0.35, 1.1),
    ("stool", 0.35, 0.8),
    ("barrel", 0.6, 1.3),
    ("crate", 0.25, 1.3),
    ("horse", 1.4, 2.6),
];

fn long(x: f64) -> Result<f64> {
    range(x, 0.1, LONGEST).map_err(|_| error("a planned length must be in 0.1..10000 m"))
}

pub(super) fn room(w: &mut Words<'_>, line: usize) -> Result<Plan> {
    let inside = match w.next("room or area")? {
        "room" => true,
        "area" => false,
        _ => {
            return Err(error(
                "use plan room WIDTH,DEPTH,HEIGHT or plan area WIDTH,DEPTH",
            ));
        }
    };
    let unit = w.unit;
    let size = w.next("a size WIDTH,DEPTH,HEIGHT")?;
    let [width, depth, height] = if !inside && size.matches(',').count() == 1 {
        let [x, y] = unit.list(size)?;
        [long(x)?, long(y)?, 0.]
    } else {
        let [x, y, z] = unit.list(size)?;
        [long(x)?, long(y)?, long(z)?]
    };
    let layers = w
        .pop("layers")
        .map(|s| {
            let [a, b] = unit.list(s)?;
            if long(a)? >= long(b)? {
                return Err(error("layers needs two rising distances from the camera"));
            }
            Ok([a, b])
        })
        .transpose()?;
    Ok(Plan {
        line,
        unit: unit.metres(),
        inside,
        size: Vec3::new(width, depth, height),
        at: w.position("at", Vec3::ZERO)?,
        yaw: w.limited("yaw", 0., -360., 360.)?,
        eye: w.pop("eye").map(|s| long(unit.len(s)?)).transpose()?,
        layers,
        gauges: vec![],
    })
}

pub(super) fn gauge(plan: &mut Plan, w: &mut Words<'_>, line: usize) -> Result<()> {
    if plan.gauges.len() >= GAUGES {
        return Err(crate::Diagnostic::limit("gauges", GAUGES));
    }
    let model = w.name()?.to_owned();
    let mut limits = [None; 3];
    if w.has() {
        let kind = w.next("a known thing")?;
        let (_, lo, hi) = KNOWN.iter().find(|k| k.0 == kind).ok_or_else(|| {
            let names: Vec<_> = KNOWN.iter().map(|k| k.0).collect();
            error(format!("use height=NUMBER or one of {}", names.join(", ")))
        })?;
        limits[2] = Some([*lo, *hi]);
    }
    for (slot, key) in limits.iter_mut().zip(["width", "depth", "height"]) {
        if let Some(s) = w.pop(key) {
            // A size read from a picture is an estimate.
            let x = long(w.unit.len(s)?)?;
            *slot = Some([x * 0.85, x * 1.15]);
        }
    }
    if limits.iter().all(Option::is_none) {
        return Err(error(
            "expected gauge MODEL door or gauge MODEL height=NUMBER",
        ));
    }
    plan.gauges.push(Gauge {
        line,
        model,
        limits,
        count: w.n("count", 1, 1000)?,
    });
    Ok(())
}
