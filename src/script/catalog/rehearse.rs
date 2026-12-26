//! Buildings are written one after another, because each one depends on the
//! lamps, names and models of those before it. Most of the time goes into
//! drawings that follow from a room alone. Those are made here ahead, for all
//! buildings at once. A wrong guess costs time but never changes a result.
use super::*;
use std::convert::Infallible;

/// Header and lines of a building, with their numbers.
pub(super) type House<'a> = (usize, &'a str, Vec<(usize, &'a str)>);

/// All buildings of a script. `skip` marks lines of own styles.
pub(super) fn houses<'a>(raw: &'a str, skip: &[bool]) -> Vec<House<'a>> {
    let mut all: Vec<House<'_>> = vec![];
    let mut open = false;
    for (i, line) in raw.lines().enumerate().filter(|(i, _)| !skip[*i]) {
        match head(line) {
            ("end", _) => open = false,
            ("building", tail) if !open => {
                open = true;
                all.push((i + 1, tail, vec![]));
            }
            ("", _) => {}
            _ if open => all.last_mut().unwrap().2.push((i + 1, line)),
            _ => {}
        }
    }
    all
}

impl Area {
    /// The same scene without anything that was built so far.
    fn stage(&self, lamps: usize) -> Self {
        let ground = self.text.lines().filter(|l| {
            let word = head(l).0;
            matches!(word, "world" | "unit" | "ground")
        });
        Self {
            text: ground.map(|l| format!("{l}\n")).collect(),
            quality: self.quality,
            unit: self.unit,
            styles: self.styles.clone(),
            grounded: self.grounded,
            valley: self.valley,
            lakes: self.lakes.clone(),
            camera: true,
            palette: true,
            drafts: self.drafts.clone(),
            usable: self.usable.clone(),
            lamps,
            ..Self::default()
        }
    }
    /// Draw the rooms of buildings on all workers.
    pub(super) fn rehearse(&self, houses: &[House<'_>]) {
        if houses.len() < 2 || theo_geom::worker_budget() < 2 {
            return;
        }
        let mut seen = BTreeSet::new();
        let mut list = vec![];
        let mut area = self.stage(self.lamps);
        for house in houses {
            let (_, tail, lines) = house;
            let before = area.lamps;
            let Ok(lit) = area.lit(tail, lines) else {
                continue;
            };
            area.lamps += lit;
            // Equal buildings at other places need the same drawings.
            let words = tail.split_ascii_whitespace().skip(1);
            let words = words.filter(|w| !w.starts_with("at=") && !w.starts_with("yaw="));
            let rooms: Vec<_> = lines.iter().map(|l| l.1).collect();
            if seen.insert((words.collect::<Vec<_>>(), rooms, area.left_lamps() > 0)) {
                list.push((house, before));
            }
        }
        if list.len() < 2 {
            return;
        }
        let act = |_, ((_, tail, lines), lamps): (&House<'_>, usize)| {
            let mut area = self.stage(lamps);
            // Whatever is wrong with it is told when it is built.
            let _ = area.building(tail, lines);
            Ok::<_, Infallible>(())
        };
        let work = list.len() * 2000;
        let _ = theo_geom::try_parts(list.into_iter(), work, |(h, _)| h.2.len() + 1, act);
    }
}
