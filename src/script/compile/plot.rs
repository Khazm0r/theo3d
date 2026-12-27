//! `plot` lines tell where buildings stand. Like `dig` they are read before
//! all others, so that terrain and scattered plants make room for them.
use super::*;
use crate::generate::plots::{MAX_PLOTS, Plot, Plots};

fn plot(tail: &str, unit: Unit) -> Result<Plot> {
    let mut w = Words::parse(tail, unit)?;
    let name = w.name()?.to_owned();
    let at = w.position("at", Vec3::ZERO)?;
    let mut rects = |key: &str| -> Result<Vec<[f64; 4]>> {
        let list = w.pop(key).into_iter().flat_map(|s| s.split('|'));
        list.map(|s| unit.list(s)).collect()
    };
    let (rooms, cellars, holes) = (rects("rooms")?, rects("cellars")?, rects("holes")?);
    let cover = w.pop("cover").into_iter().flat_map(|s| s.split('|'));
    let cover = cover.map(|s| unit.list(s)).collect::<Result<_>>()?;
    let plot = Plot {
        name,
        at: [at.x, at.y],
        yaw: w.opt("yaw", 0.)?,
        level: w.len("level", 0.)?,
        firm: false,
        view: None,
        rooms,
        cover,
        cellars,
        holes,
    };
    let view = w.pop("view").map(|s| unit.list(s)).transpose()?;
    w.finish()?;
    Ok(Plot { view, ..plot })
}

pub(in crate::script) fn find(source: &super::super::catalog::Source<'_>) -> Result<Plots> {
    let mut unit = Unit::default();
    let mut inside = false;
    let mut plots = vec![];
    let text = source.text.trim_start_matches('\u{feff}');
    for (i, s) in text.lines().enumerate() {
        let (cmd, tail) = split(s.split('#').next().unwrap_or("").trim());
        match cmd {
            "model" => inside = true,
            "end" => inside = false,
            // A wrong unit is reported later with its line.
            "unit" if !inside => unit = Unit::parse(tail).unwrap_or(unit),
            "plot" if !inside => {
                if plots.len() == MAX_PLOTS {
                    return Err(
                        Diagnostic::limit("plots", MAX_PLOTS).detail("line", source.line(i))
                    );
                }
                plots.push(plot(tail, unit).map_err(|e| e.detail("line", source.line(i)))?);
            }
            _ => {}
        }
    }
    Ok(Plots::new(plots))
}

impl State {
    /// Give the ground its buildings and its place in the world.
    pub(super) fn settle(&mut self) {
        if let Some(at) = self.job.get("origin").cloned() {
            self.job["ground"]["origin"] = at;
        }
        if !self.hills.is_empty() {
            let all: Vec<_> = self.hills.iter().map(|h| &h.1).collect();
            self.job["ground"]["hills"] = json!(all);
        }
        if !self.layout.plots.is_empty() {
            let firm = !self.hills.is_empty();
            let plots = &self.layout.plots;
            self.job["ground"]["plots"] = if firm {
                json!(plots.firm())
            } else {
                json!(plots)
            };
        }
    }
    /// Models of the catalog that found no place beside the buildings.
    pub(super) fn prune(&mut self) {
        let layout = &self.layout;
        let gone: BTreeSet<_> = layout
            .skipped
            .iter()
            .filter(|id| !layout.members.iter().any(|p| p.id == **id))
            .flat_map(|id| {
                let all = self.families.get(id).cloned().unwrap_or(vec![id.clone()]);
                all.into_iter()
                    .flat_map(|n| self.aliases.get(&n).cloned().unwrap_or_default())
            })
            .collect();
        self.drop_models(&gone);
    }
    pub(super) fn drop_models(&mut self, gone: &BTreeSet<String>) {
        if gone.is_empty() {
            return;
        }
        let keep: Vec<_> = self
            .locations
            .models
            .iter()
            .map(|m| !gone.contains(&m.id))
            .collect();
        let mut k = keep.iter();
        self.prototypes.retain(|_| k.next() == Some(&true));
        let mut k = keep.iter();
        self.locations.models.retain(|_| k.next() == Some(&true));
    }
}
