//! What the ground and the paths have to know about a finished floor plan.
use super::super::plots::{Ask, House};
use super::rooms::{Plan, STOREY};
use super::*;

impl Plan<'_> {
    /// What the ground has to know about this building.
    pub fn ask(&self, base: f64) -> Ask {
        let floor = self.entrance.as_ref().map_or(0, |e| e.0);
        let floor = self.rooms[floor].at[2];
        let ground = floor - base;
        let mut rooms: Vec<[f64; 4]> = vec![];
        let (mut cellars, mut holes) = (vec![], vec![]);
        let holds = |a: &[f64; 4], b: &[f64; 4]| {
            a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
        };
        for r in &self.rooms {
            let q = r.outer().0;
            if r.at[2] < floor - 0.1 {
                cellars.push(q);
                // A tall cellar also opens the ground above.
                if r.at[2] + r.size[2] + 0.5 * STOREY > ground - 0.1 {
                    holes.push(r.inner().0);
                }
            }
            if !rooms.iter().any(|o| holds(o, &q)) {
                rooms.retain(|o| !holds(&q, o));
                rooms.push(q);
            }
        }
        for s in &self.stairs {
            let low = self.rooms[s.lower].at[2];
            let level = self.rooms[s.upper].at[2];
            if low < ground - 0.1 && level > ground - 0.1 {
                holes.push(s.rect(s.well).0);
            }
        }
        Ask {
            rooms,
            cellars,
            holes,
            floor,
            base,
        }
    }
    pub fn house(&self, site: &Site) -> House {
        let world = |x: f64, y: f64| {
            let [a, b] = site.turn(x, y);
            [site.at.x + a, site.at.y + b]
        };
        let rooms = self.ask(0.).rooms;
        let rooms = rooms
            .iter()
            .map(|[a, b, c, d]| [world(*a, *c), world(*b, *c), world(*b, *d), world(*a, *d)]);
        let door = self.entrance.as_ref().map(|(i, o)| {
            let [a, b, c, d] = self.rooms[*i].outer().0;
            let (p, v) = match o.side {
                0 => ([o.at, c], [0., -1.]),
                1 => ([b, o.at], [1., 0.]),
                2 => ([o.at, d], [0., 1.]),
                _ => ([a, o.at], [-1., 0.]),
            };
            (world(p[0], p[1]), site.turn(v[0], v[1]))
        });
        House {
            name: site.id.clone(),
            door,
            rooms: rooms.collect(),
        }
    }
}
