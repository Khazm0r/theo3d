//! What the weather left of the parts of a ruin. The same ruin is built twice
//! in one run, with and without its furniture, and most of it stays the same.
use super::*;
use std::collections::HashMap;

/// The jagged edge of a part and the uneven edge of its roof reach this far.
const AROUND: f64 = 0.6;

/// Meshes that are left of each part, by all that the weather reads of it.
pub(in super::super) struct Past {
    of: Settings,
    tops: Tops,
    /// Its caps, firm walls and shares.
    grids: [HashMap<(i64, i64), f64, Quick>; 3],
    left: HashMap<u128, Option<Vec<Mesh>>, Quick>,
}
/// Size, seed, turn and place of a ruin.
type Settings = (u64, u32, u64, [u64; 3]);

fn settings(c: &Crumble) -> Settings {
    let at = c.at.to_array().map(f64::to_bits);
    (c.ruin.to_bits(), c.seed, c.yaw.to_bits(), at)
}
/// A part in its place.
pub(super) fn print(body: &Mesh, frame: &Frame, turn: f64, soft: bool) -> u128 {
    let mut print = theo_geom::Print::default();
    print.word(body.vertices.len() as u64);
    body.vertices
        .iter()
        .for_each(|v| print.numbers(&v.to_array()));
    for t in &body.triangles {
        t.iter().for_each(|i| print.word(u64::from(*i)));
    }
    print.numbers(&frame.at.to_array());
    print.numbers(&[frame.sin, frame.cos, frame.scale, turn]);
    print.word(u64::from(soft));
    print.finish()
}

impl Past {
    pub(super) fn new(ruin: Ruin<'_>, left: HashMap<u128, Option<Vec<Mesh>>, Quick>) -> Self {
        Self {
            of: settings(ruin.c),
            tops: ruin.tops,
            grids: [ruin.caps, ruin.firm, ruin.shares],
            left,
        }
    }
    pub(super) fn fits(&self, c: &Crumble) -> bool {
        self.of == settings(c)
    }
    /// The same part again, if nothing over and around it has changed.
    pub(super) fn find(
        &self,
        print: u128,
        b: &Bounds,
        ruin: &Ruin<'_>,
    ) -> Option<&Option<Vec<Mesh>>> {
        let left = self.left.get(&print)?;
        let same = |cell: f64, old: &HashMap<_, f64, Quick>, new: &HashMap<_, f64, Quick>| {
            let key = |v: f64| (v / cell).floor() as i64;
            let (x, y) = (
                key(b.lo.x - AROUND)..=key(b.hi.x + AROUND),
                key(b.lo.y - AROUND)..=key(b.hi.y + AROUND),
            );
            x.flat_map(|i| y.clone().map(move |j| (i, j)))
                .all(|k| old.get(&k).map(|v| v.to_bits()) == new.get(&k).map(|v| v.to_bits()))
        };
        let grids = self
            .grids
            .iter()
            .zip([&ruin.caps, &ruin.firm, &ruin.shares]);
        let same = same(self.tops.cell, &self.tops.map, &ruin.tops.map)
            && grids.into_iter().all(|(a, b)| same(CAP, a, b));
        same.then_some(left)
    }
}
