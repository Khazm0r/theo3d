//! `hill` lines raise the ground. Like `plot` they are read before all others,
//! so that whatever stands on the ground follows them.
use super::*;
use crate::generate::hills::{Hill, MAX_HILLS};

/// The finished line, whose top has a height in the world.
pub(in crate::script) fn read(tail: &str, unit: Unit) -> Result<Hill> {
    let mut w = Words::parse(tail, unit)?;
    let at = unit.list(w.next("a place x,y")?)?;
    let top = w.pop("top").map(|s| unit.list(s)).transpose()?;
    let hill = Hill {
        at,
        yaw: w.opt("yaw", 0.)?,
        top: top.ok_or_else(|| error("hill needs top=width,depth"))?,
        level: w.len("level", 0.)?,
        slope: w.opt("slope", 0.35)?,
    };
    w.finish()?;
    hill.check()?;
    Ok(hill)
}
/// All hills with their lines.
pub(super) fn find(source: &super::super::catalog::Source<'_>) -> Result<Vec<(usize, Hill)>> {
    let mut unit = Unit::default();
    let mut inside = false;
    let mut hills = vec![];
    let text = source.text.trim_start_matches('\u{feff}');
    for (i, s) in text.lines().enumerate() {
        let (cmd, tail) = split(s.split('#').next().unwrap_or("").trim());
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            // A wrong unit is reported later with its line.
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "hill" if !inside => {
                let line = source.line(i);
                if hills.len() == MAX_HILLS {
                    return Err(Diagnostic::limit("hills", MAX_HILLS).detail("line", line));
                }
                hills.push((line, read(tail, unit).map_err(|e| e.detail("line", line))?));
            }
            _ => {}
        }
    }
    Ok(hills)
}
/// Those that a person does not climb, for the check.
pub(super) fn steep(hills: &[(usize, Hill)]) -> Vec<(usize, Vec3, f64)> {
    let all = hills.iter();
    all.filter(|(_, h)| h.slope > crate::world::check::STEEP)
        .map(|(line, h)| {
            let (s, c) = libm::sincos(h.yaw.to_radians());
            let front = 0.5 * h.top[1];
            let at = Vec3::new(h.at[0] + s * front, h.at[1] - c * front, h.level);
            (*line, at, h.slope)
        })
        .collect()
}
