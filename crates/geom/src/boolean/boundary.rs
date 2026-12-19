//! Separate edge-connected components and validate after all constructions.
use super::{
    BooleanResult, Component, Contact, FaceSource, Result, Shell, check_shell_separation,
    construction,
};
use crate::{Mesh, Size, Vec3, validate};
use std::collections::{BTreeMap, btree_map::Entry};

#[derive(Default)]
pub(super) struct Boundary {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<([u32; 3], FaceSource)>,
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

#[derive(Default)]
struct Piece {
    mesh: Mesh,
    local: BTreeMap<u32, u32>,
    sources: Vec<FaceSource>,
}

impl Boundary {
    pub fn finish(self, contact: Contact) -> Result<BooleanResult> {
        let n = self.faces.len();
        Size {
            vertices: self.vertices.len(),
            triangles: n,
        }
        .check()?;
        // Never weld by distance. The construction provides shared point IDs.
        let mut edges = BTreeMap::new();
        let mut labels: Vec<_> = (0..n).collect();
        for (i, &(tri, _)) in self.faces.iter().enumerate() {
            for j in 0..3 {
                let (u, v) = (tri[j], tri[(j + 1) % 3]);
                match edges.entry((u.min(v), u.max(v))) {
                    Entry::Vacant(slot) => {
                        slot.insert((i, u < v));
                    }
                    Entry::Occupied(mut slot) => {
                        let (prev, forward) = *slot.get();
                        if prev == usize::MAX || forward == (u < v) {
                            return Err(construction(
                                "boundary edge is non-manifold or inconsistently oriented",
                            ));
                        }
                        slot.get_mut().0 = usize::MAX;
                        let a = root(&mut labels, i);
                        let b = root(&mut labels, prev);
                        labels[a.max(b)] = a.min(b);
                    }
                }
            }
        }
        if edges.values().any(|&(i, _)| i != usize::MAX) {
            return Err(construction("boundary has an open edge"));
        }
        let mut pieces = BTreeMap::<usize, Piece>::new();
        for (i, (face, source)) in self.faces.into_iter().enumerate() {
            let piece = pieces.entry(root(&mut labels, i)).or_default();
            let triangle = face.map(|id| {
                *piece.local.entry(id).or_insert_with(|| {
                    let index = piece.mesh.vertices.len() as u32;
                    piece.mesh.vertices.push(self.vertices[id as usize]);
                    index
                })
            });
            piece.mesh.triangles.push(triangle);
            piece.sources.push(source);
        }
        let mut components = vec![];
        let mut cavities = vec![];
        for mut piece in pieces.into_values() {
            let inner = validate::screen_for_repair(&piece.mesh)? < 0.;
            if inner {
                for f in &mut piece.mesh.triangles {
                    f.swap(1, 2);
                }
            }
            let shell = Shell {
                solid: piece.mesh.validate()?,
                origins: piece.sources,
            };
            if inner {
                cavities.push(shell);
            } else {
                components.push(Component::new(shell));
            }
        }
        if components.len() + cavities.len() > 1 {
            check_shell_separation(
                components
                    .iter()
                    .map(|c| &c.outer.solid)
                    .chain(cavities.iter().map(|s| &s.solid)),
            )?;
        }
        let n = components.len();
        let parents = super::chain::parents(
            components
                .iter()
                .map(|c| (false, &c.outer.solid))
                .chain(cavities.iter().map(|s| (true, &s.solid))),
        )?;
        for (cavity, parent) in cavities.into_iter().zip(&parents[n..]) {
            let i = parent.ok_or_else(|| construction("uncontained cavity"))?;
            components[i].cavities.push(cavity);
        }
        Ok(BooleanResult {
            contact,
            components,
            touching: false,
        })
    }
}
