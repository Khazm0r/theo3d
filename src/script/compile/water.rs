//! `dig` lines describe the waters of a scene. They are read before all
//! others, because terrain and scattered plants make room for them.
use super::super::build::garden::pool;
use super::*;
use crate::generate::basin::{Basin, Waters};

fn dig(tail: &str, unit: Unit) -> Result<Basin> {
    let mut w = Words::parse(tail, unit)?;
    let at = w.position("at", Vec3::ZERO)?;
    let yaw = w.opt("yaw", 0.)?;
    let sd = w.pop("seed").map_or(Ok(1), to_seed)?;
    let mat = ident(w.pop("water").unwrap_or("Water"))?;
    let fine = w.len("fine", 0.)?;
    let mut basin = pool::parse(&mut w, sd, mat)?;
    w.finish()?;
    basin.at = at.to_array();
    basin.yaw = yaw;
    basin.fine = fine;
    Ok(basin)
}

pub(super) fn find(source: &super::super::catalog::Source<'_>) -> Result<Waters> {
    let mut unit = Unit::default();
    let mut inside = false;
    let mut plans = vec![];
    for (i, s) in source
        .text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
    {
        let (cmd, tail) = split(s.split('#').next().unwrap_or("").trim());
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            // A wrong unit is reported later with its line.
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "dig" if !inside => {
                if plans.len() == 32 {
                    return Err(Diagnostic::limit("waters", 32).detail("line", source.line(i)));
                }
                let plan = dig(tail, unit).and_then(Basin::plan);
                plans.push(plan.map_err(|e| e.detail("line", source.line(i)))?);
            }
            _ => {}
        }
    }
    Ok(Waters(Arc::new(plans)))
}

/// Line of each `dig`, in the order of `find`.
pub(super) fn lines(source: &super::super::catalog::Source<'_>) -> Vec<usize> {
    let text = source.text.trim_start_matches('\u{feff}');
    let mut inside = false;
    let mut list = vec![];
    for (i, s) in text.lines().enumerate() {
        match split(s.split('#').next().unwrap_or("").trim()).0 {
            "model" => inside = true,
            "end" => inside = false,
            "dig" if !inside => list.push(source.line(i)),
            _ => {}
        }
    }
    list
}
