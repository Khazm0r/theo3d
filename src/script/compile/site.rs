//! `site`, `fits` and `odd=true`: what the author says about places. Only the
//! check reads them, the world stays the same.
use super::*;
use crate::world::Zone;
use crate::world::check::fit::{Fits, PLACES, SITES, Site};

/// More open places than that belong into several scenes.
const MOST: usize = 256;

fn place(word: &str, all: &[&'static str]) -> Result<&'static str> {
    all.iter()
        .find(|k| **k == word)
        .copied()
        .ok_or_else(|| error(format!("unknown place {word:.24}, use {}", all.join(", "))))
}

impl State {
    /// `site Cemetery graveyard 20,8 18,12 yaw=30`
    pub(super) fn site(&mut self, w: &mut Words<'_>, line: usize) -> Result<()> {
        let name = w.name()?.to_owned();
        let kind = place(w.next("a kind of place")?, &SITES)?;
        let at = w.place()?;
        let [x, y] = w.unit.list(w.next("a size W,D")?)?;
        let sites = &mut self.known.sites;
        if sites.iter().any(|s| s.zone.name == name) {
            return Err(error(format!("duplicate site {name}")));
        }
        if sites.len() >= MOST {
            return Err(Diagnostic::limit("sites", MOST));
        }
        sites.push(Site {
            kind,
            zone: Zone {
                group: String::new(),
                name,
                at,
                size: Vec3::new(positive(x)?, positive(y)?, 0.),
                sides: None,
                yaw: w.opt("yaw", 0.)?,
                line,
            },
        });
        Ok(())
    }
    /// `fits Cauldron kitchen,store`
    pub(super) fn fits(&mut self, w: &mut Words<'_>) -> Result<()> {
        let name = w.name()?.to_owned();
        let places = w.next("places, for example kitchen,store")?;
        let places = places.split(',').map(|p| place(p, &PLACES));
        let places = places.collect::<Result<_>>()?;
        if self.known.fits.iter().any(|f| f.name == name) {
            return Err(error(format!("duplicate fits {name}")));
        }
        let line = self.layout.line;
        self.known.fits.push(Fits { name, places, line });
        Ok(())
    }
    /// The models may follow below their `fits` line.
    pub(super) fn fitting(&self) -> Result<()> {
        for f in &self.known.fits {
            let known =
                self.aliases.contains_key(&f.name) || crate::script::catalog::listed(&f.name);
            if !known {
                let why = format!("fits names the unknown model {}", f.name);
                return Err(error(why).detail("line", f.line));
            }
        }
        Ok(())
    }
    /// Remember the line of a placement with `odd=true`.
    pub(super) fn meant(&mut self, w: &mut Words<'_>) -> Result<()> {
        if w.flag("odd")? {
            self.known.odd.insert(self.layout.line);
        }
        Ok(())
    }
}
