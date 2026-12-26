//! `marks` and `mark`: what a game wants to know about places in the scene.
//! They are found after everything is built and change no model.
use super::*;
use crate::world::marks::{Beat, Kind, Single, Wish};

/// Of one kind in one line.
const MOST: usize = 500;
const ROUTES: usize = 100;
/// Lines of the author.
const LINES: usize = 1000;

impl State {
    /// `marks start enemies=8 treasures=5 seed=3 area=0,0,40,40`
    pub(super) fn marks(&mut self, w: &mut Words<'_>, line: usize) -> Result<()> {
        let mut wish = Wish {
            line,
            ..Wish::default()
        };
        while w.has() {
            if w.next("start")? != "start" || wish.counts[0] > 0 {
                return Err(error(
                    "use marks start enemies=8 treasures=5, see theo spec script",
                ));
            }
            wish.counts[0] = 1;
        }
        for kind in &Kind::ALL[1..] {
            wish.counts[*kind as usize] = w.whole(kind.plural(), 0, MOST)?;
        }
        wish.routes = w.whole("routes", 0, ROUTES)?;
        if wish.routes == 0 && wish.counts.iter().all(|n| *n == 0) {
            return Err(error(
                "marks needs start or a number, for example marks start enemies=8 treasures=5",
            ));
        }
        wish.seed = w.pop("seed").map_or(Ok(self.seed), to_seed)?;
        if let Some(area) = w.pop("area") {
            let [a, b, c, d] = w.unit.list(area)?;
            if a >= c || b >= d {
                let why = "use area=x0,y0,x1,y1 with the lower corner first";
                return Err(error(why).detail("option", "area"));
            }
            wish.area = Some([a, b, c, d]);
        }
        wish.within = w.pop("in").map(str::to_owned);
        for (key, to) in [("away", &mut wish.away), ("apart", &mut wish.apart)] {
            if w.has_key(key) {
                *to = Some(w.limited_len(key, 0., 0., 2000.)?);
            }
        }
        if self.marks.wishes.len() >= 64 {
            return Err(Diagnostic::limit("marks", 64));
        }
        self.marks.wishes.push(wish);
        Ok(())
    }

    /// `mark Boss enemy 4,5 yaw=90` or `mark Watch route 0,0 8,0 8,6`
    pub(super) fn mark(&mut self, w: &mut Words<'_>, line: usize) -> Result<()> {
        let name = w.name()?.to_owned();
        let order = &mut self.marks;
        let singles = order.singles.iter().map(|m| &m.name);
        let mut names = singles.chain(order.beats.iter().map(|b| &b.name));
        if names.any(|n| *n == name) {
            return Err(error(format!("duplicate mark {name}")));
        }
        if order.singles.len() + order.beats.len() >= LINES {
            return Err(Diagnostic::limit("marks", LINES));
        }
        let word = w.next("a kind of mark")?;
        let within = w.pop("in").map(str::to_owned);
        if word == "route" {
            let mut points = vec![];
            while w.has() {
                points.push(w.unit.list(w.next("a point x,y")?)?);
            }
            if !(2..=64).contains(&points.len()) {
                return Err(error("a route needs 2 to 64 points x,y"));
            }
            let closed = w.flag("closed")?;
            if closed && points.len() < 3 {
                return Err(error("a closed route needs 3 points").detail("option", "closed"));
            }
            order.beats.push(Beat {
                line,
                name,
                points,
                closed,
                within,
            });
            return Ok(());
        }
        let Some(kind) = Kind::ALL.into_iter().find(|k| k.name() == word) else {
            let all = Kind::ALL.map(Kind::name).join(", ");
            let why = format!("unknown mark {word:.24}, use {all} or route");
            return Err(error(why));
        };
        if kind == Kind::Start && order.singles.iter().any(|m| m.kind == kind) {
            return Err(error("a scene has one mark of the kind start"));
        }
        let text = w.next("a position x,y or x,y,z")?;
        let at = w.unit.place(text)?;
        let yaw = w.has_key("yaw").then(|| w.opt("yaw", 0.)).transpose()?;
        order.singles.push(Single {
            line,
            name,
            kind,
            at,
            high: text.matches(',').count() == 2,
            yaw,
            within,
        });
        Ok(())
    }
}
