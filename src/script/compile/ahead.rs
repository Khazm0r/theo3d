//! Models are lowered one after another, because names, limits and the first
//! error depend on their order. What a model looks like follows from its own
//! lines and the materials alone. That is drawn here ahead, for all models at
//! once. A wrong guess costs time but never changes a result.
use super::*;
use std::convert::Infallible;

/// Below this many models nothing is won.
const LEAST: usize = 16;

/// Models of a script with the materials they can choose from.
#[derive(Default)]
pub(super) struct Queue {
    models: Vec<(String, usize, GroupInput, usize)>,
    palettes: Vec<BTreeMap<String, Value>>,
    /// Number of own materials in the last palette, None after a local one.
    known: Option<usize>,
}

impl State {
    /// Put a model aside instead of lowering it.
    pub(super) fn later(&mut self, id: String, line: usize, input: GroupInput, local: bool) {
        let Some(queue) = &mut self.queue else { return };
        let now = (!local).then_some(self.custom_materials.len());
        if now.is_none() || queue.known != now {
            queue.palettes.push(self.materials.clone());
            queue.known = now;
        }
        let palette = queue.palettes.len() - 1;
        queue.models.push((id, line, input, palette));
    }
    /// Draw the models of a script on all workers. Mistakes are told later.
    pub(super) fn draw_ahead(&mut self, source: &super::super::catalog::Source<'_>) {
        let blocks = source.text.lines().filter(|l| l.trim() == "end").count();
        if blocks < LEAST || theo_geom::worker_budget() < 2 {
            return;
        }
        let mut probe = Self {
            draft: self.draft,
            materials: default_materials(),
            queue: Some(Queue::default()),
            ..Self::default()
        };
        let text = source.text.trim_start_matches('\u{feff}');
        for (index, s) in text.lines().enumerate() {
            let s = s.split('#').next().unwrap_or("").trim();
            let words = matches!(split(s).0, "world" | "unit" | "mat" | "material" | "model");
            if s.is_empty() || probe.current.is_none() && !words {
                continue;
            }
            if probe.instruction(s, source.line(index)).is_err() {
                break;
            }
        }
        let Queue {
            models, palettes, ..
        } = probe.queue.take().unwrap_or_default();
        let known = |(id, _, input, palette): &(String, usize, GroupInput, usize)| {
            let old = self.previous.0.get(id);
            old.is_some_and(|t| t.fits(input, &palettes[*palette]))
        };
        let models: Vec<_> = models.into_iter().filter(|m| !known(m)).collect();
        if models.len() < LEAST {
            return;
        }
        let size = |m: &(String, usize, GroupInput, usize)| -> usize {
            m.2.lines.iter().map(|l| l.1.len()).sum()
        };
        let work = models.iter().map(size).sum();
        let act = |_, (id, line, input, palette): (String, usize, GroupInput, usize)| {
            let made = draw(&id, line, &input, &palettes[palette], true).ok();
            Ok::<_, Infallible>(made.map(|m| (id, m.template(line, input))))
        };
        let made = theo_geom::try_parts(models.into_iter(), work, size, act);
        let made = made.unwrap_or_else(|e| match e {});
        self.previous.0.extend(made.into_iter().flatten());
    }
}
