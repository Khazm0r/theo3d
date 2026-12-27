//! What the ground and the paths have to know about a finished floor plan.
use super::super::plots::{Ask, House};
use super::rooms::{Plan, Room, STOREY};
use super::*;

impl Room<'_> {
    /// Whether it reaches the ground from below or stands on it.
    fn rises(&self, ground: f64) -> bool {
        self.at[2] + self.size[2] + 0.5 * STOREY > ground - 0.1
    }
    /// Rectangles that fill its floor. Those of a round room end in its walls.
    fn opening(&self) -> Vec<[f64; 4]> {
        let q = self.inner().0;
        if self.round.is_none() {
            return vec![q];
        }
        let (n, half) = (8, 0.5 * (q[1] - q[0]));
        let mid = [0.5 * (q[0] + q[1]), 0.5 * (q[2] + q[3])];
        let at = |i: i32| half * f64::from(i) / f64::from(n);
        (-n..n)
            .map(|i| {
                let near = at(i).abs().min(at(i + 1).abs());
                let long = (half * half - near * near).sqrt();
                [
                    mid[0] + at(i),
                    mid[0] + at(i + 1),
                    mid[1] - long,
                    mid[1] + long,
                ]
            })
            .collect()
    }
}
/// Outer edges of rooms, without those inside of a larger one.
fn outlines<'a>(all: impl Iterator<Item = &'a Room<'a>>) -> Vec<[f64; 4]> {
    let holds =
        |a: &[f64; 4], b: &[f64; 4]| a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3];
    let mut rooms: Vec<[f64; 4]> = vec![];
    for q in all.map(|r| r.outer().0) {
        if !rooms.iter().any(|o| holds(o, &q)) {
            rooms.retain(|o| !holds(&q, o));
            rooms.push(q);
        }
    }
    rooms
}

impl Plan<'_> {
    /// What the ground has to know about this building.
    pub fn ask(&self, base: f64, dungeon: bool) -> Ask {
        let floor = self.entrance.as_ref().map_or(0, |e| e.0);
        let floor = self.rooms[floor].at[2];
        let ground = floor - base;
        let (mut cellars, mut holes) = (vec![], vec![]);
        for r in &self.rooms {
            let q = r.outer().0;
            if r.at[2] < floor - 0.1 {
                cellars.push(q);
                // A tall cellar also opens the ground above.
                if r.rises(ground) {
                    holes.extend(r.opening());
                }
            }
        }
        for s in &self.stairs {
            let low = self.rooms[s.lower].at[2];
            let level = self.rooms[s.upper].at[2];
            if low < ground - 0.1 && level > ground - 0.1 {
                holes.push(s.rect(s.well).0);
            }
        }
        for s in &self.spirals {
            let (low, r) = (&self.rooms[s.lower], &self.rooms[s.upper]);
            if low.at[2] < ground - 0.1 && r.at[2] > ground - 0.1 && !low.rises(ground) {
                holes.extend(low.opening());
            }
        }
        // A dungeon lies in the ground, whose shape stays above it.
        let wide = dungeon || self.rooms.iter().any(|r| r.gate.is_some());
        let above = |r: &&Room<'_>| !wide || r.at[2] >= floor - 0.1;
        // Some earth lies on their roofs.
        let roof = |r: &Room<'_>| {
            let ([a, b, c, d], top) = (r.outer().0, r.at[2] + r.size[2]);
            [a, b, c, d, ground - top - r.hat() - 0.15]
        };
        let under = |r: &&Room<'_>| r.at[2] < floor - 0.1;
        let deep = |r: &Room<'_>| {
            let low = r.at[2];
            (r.outer().0, [low, low + r.size[2] + r.hat()])
        };
        Ask {
            rooms: outlines(self.rooms.iter().filter(above)),
            cover: self.rooms.iter().filter(|r| !above(r)).map(roof).collect(),
            cellars,
            deep: self.rooms.iter().filter(under).map(deep).collect(),
            porch: self.porch(base),
            holes,
            floor,
            base,
        }
    }
    /// Level ground before the entrance for its porch and steps.
    fn porch(&self, base: f64) -> Option<[f64; 4]> {
        let (i, o) = self.entrance.as_ref()?;
        let r = &self.rooms[*i];
        let [a, b, c, d] = r.outer().0;
        let across = if o.side % 2 == 0 { b - a } else { d - c };
        let (half, deep) = if r.style.name == "temple" {
            let deep = (0.35 * across).clamp(2., 6.) + 0.6;
            (0.5 * across + 0.6, deep)
        } else {
            (3f64.min(0.5 * across), 2.6)
        };
        // Steps of 17 by 33 cm.
        let deep = deep + base / 0.17 * 0.33;
        Some(match o.side {
            0 => [o.at - half, o.at + half, c - deep, c],
            1 => [b, b + deep, o.at - half, o.at + half],
            2 => [o.at - half, o.at + half, d, d + deep],
            _ => [a - deep, a, o.at - half, o.at + half],
        })
    }
    pub fn house(&self, site: &Site, base: f64) -> House {
        let world = |x: f64, y: f64| {
            let [a, b] = site.turn(x, y);
            [site.at.x + a, site.at.y + b]
        };
        let gate = self.rooms.iter().any(|r| r.gate.is_some());
        // Nobody has to walk around a cellar.
        let floor = self.entrance.as_ref().map_or(0, |e| e.0);
        let ground = self.rooms[floor].at[2] - base;
        let walls = outlines(self.rooms.iter().filter(|r| r.rises(ground)));
        // Of a dungeon only the gate can be seen.
        let rooms = if gate {
            walls.clone()
        } else {
            outlines(self.rooms.iter())
        };
        let outline =
            |[a, b, c, d]: &[f64; 4]| [(a, c), (b, c), (b, d), (a, d)].map(|p| world(*p.0, *p.1));
        let first = self.entrance.as_ref().map(|e| self.rooms[e.0].style.name);
        let steps = self
            .porch(base)
            .filter(|_| base > 0. || first == Some("temple"));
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
            rooms: rooms.iter().map(outline).collect(),
            walls: walls.iter().map(outline).collect(),
            steps: steps.as_ref().map(outline),
        }
    }
}
