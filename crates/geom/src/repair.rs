//! Opt-in, geometry-preserving repairs on raw input. A repair can fail.
//! Neither validation nor export calls this module automatically.
use crate::topology::{next_corner, repair_pairs, vertex};
use crate::validate::screen_for_repair;
use crate::{GeometryError, Mesh, Solid};

/// Each permission is independent. By default nothing can be changed.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct RepairOptions {
    /// Identify *referenced* vertices with exactly equal positions.
    pub weld: bool,
    /// Keep the first face for each unordered triple of indices.
    pub dedup: bool,
    /// Remove unreferenced vertices, preserving order.
    pub unused: bool,
    /// Propagate winding constraints and choose the outward orientation.
    pub orient: bool,
}

/// Changed elements in input order. Pairs are [removed, retained].
/// Retained vertices and faces keep their relative order. No point moves.
#[derive(Debug, Clone, PartialEq)]
pub struct RepairLog {
    pub welded: Vec<[u32; 2]>,
    pub duplicates: Vec<[u32; 2]>,
    pub unused: Vec<u32>,
    pub flipped: Vec<u32>,
    /// Change in unsigned enclosed volume, in cubic metres. No value is
    /// claimed for an open, duplicated or inconsistently oriented input.
    pub volume_delta: Option<f64>,
}

impl RepairLog {
    pub fn changes(&self) -> usize {
        self.welded.len() + self.duplicates.len() + self.unused.len() + self.flipped.len()
    }
}

impl Mesh {
    /// Repair with explicit permissions, returning a fully revalidated solid.
    /// No hole filling, proximity welding or automatic removal of bad faces.
    ///
    /// ```
    /// use theo_geom::{Primitive, RepairOptions, Vec3};
    /// let mut m = Primitive::Cuboid { size: Vec3::ONE }.mesh()?;
    /// m.triangles[4].swap(1,2);
    /// assert!(m.inspect().is_err());
    /// let (solid, log) = m.repair(RepairOptions { orient:true, ..Default::default() })?;
    /// assert_eq!(log.flipped, [4]);
    /// assert_eq!(solid.metrics().volume, 1.);
    /// # Ok::<(), theo_geom::GeometryError>(())
    /// ```
    pub fn repair(mut self, allow: RepairOptions) -> Result<(Solid, RepairLog), GeometryError> {
        let mut log = RepairLog {
            welded: vec![],
            duplicates: vec![],
            unused: vec![],
            flipped: vec![],
            volume_delta: Some(0.),
        };
        if allow == RepairOptions::default() {
            return Ok((self.validate()?, log));
        }
        // Never allow cleanup to hide an invalid index, coordinate, or face.
        let initial = screen_for_repair(&self)?;
        let mut ids = OriginalIds {
            vertices: (0..self.vertices.len() as u32).collect(),
            faces: (0..self.triangles.len() as u32).collect(),
        };
        if allow.weld {
            weld(&mut self, &mut log);
        }
        if allow.dedup {
            dedup(&mut self, &mut ids, &mut log);
        }
        if allow.unused || !log.welded.is_empty() {
            compact(&mut self, &mut ids, &mut log, allow.unused);
        }
        let candidate_volume = (log.changes() == 0).then_some(initial);
        if allow.orient {
            orient(&mut self, &ids, &mut log, candidate_volume).map_err(|e| ids.original(e))?;
        }
        let solid = self.validate().map_err(|e| ids.original(e))?;
        let consistently_wound =
            log.flipped.is_empty() || log.flipped.len() == solid.metrics().size.triangles;
        log.volume_delta = candidate_volume
            .filter(|_| consistently_wound)
            .map(|before| solid.metrics().volume - before.abs());
        Ok((solid, log))
    }
}

/// Keep error witnesses in the user's index space even after compaction.
struct OriginalIds {
    vertices: Vec<u32>,
    faces: Vec<u32>,
}

impl OriginalIds {
    fn original(&self, mut error: GeometryError) -> GeometryError {
        let vertex = |i: u32| self.vertices[i as usize];
        let face = |i: usize| self.faces[i] as usize;
        match &mut error {
            GeometryError::Duplicate { faces } | GeometryError::Intersection { faces } => {
                *faces = faces.map(face)
            }
            GeometryError::NonOrientable { vertices } => *vertices = vertices.map(vertex),
            GeometryError::Topology(t) => {
                t.first_bad_vertex = t.first_bad_vertex.map(vertex);
                t.first_bad_edge = t.first_bad_edge.map(|pair| pair.map(vertex));
            }
            GeometryError::Degenerate { face: i } => *i = face(*i),
            _ => {}
        }
        error
    }
}

fn used_vertices(mesh: &Mesh) -> Vec<bool> {
    let mut used = vec![false; mesh.vertices.len()];
    for &v in mesh.triangles.iter().flatten() {
        used[v as usize] = true;
    }
    used
}

fn weld(mesh: &mut Mesh, log: &mut RepairLog) {
    let used = used_vertices(mesh);
    let mut order: Vec<u32> = (0..mesh.vertices.len() as u32)
        .filter(|&i| used[i as usize])
        .collect();
    // Normalize signed zero in the sort key only. Keep the representative's
    // exact original coordinates. Non-finite inputs were rejected upstream.
    let point = |i: u32| mesh.vertices[i as usize];
    order.sort_unstable_by_key(|&i| {
        (
            point(i)
                .to_array()
                .map(|x| if x == 0. { 0 } else { x.to_bits() }),
            i,
        )
    });
    let mut representative: Vec<u32> = (0..mesh.vertices.len() as u32).collect();
    for group in order.chunk_by(|&a, &b| point(a) == point(b)) {
        for &i in &group[1..] {
            representative[i as usize] = group[0];
            log.welded.push([i, group[0]]);
        }
    }
    log.welded.sort_unstable();
    for v in mesh.triangles.iter_mut().flatten() {
        *v = representative[*v as usize];
    }
}

fn dedup(mesh: &mut Mesh, ids: &mut OriginalIds, log: &mut RepairLog) {
    let key = |i: u32| {
        let mut indices = mesh.triangles[i as usize];
        indices.sort_unstable();
        indices
    };
    let mut order = ids.faces.clone();
    order.sort_unstable_by_key(|&i| (key(i), i));
    let mut keep = vec![true; order.len()];
    for group in order.chunk_by(|&a, &b| key(a) == key(b)) {
        for &i in &group[1..] {
            keep[i as usize] = false;
            log.duplicates.push([i, group[0]]);
        }
    }
    log.duplicates.sort_unstable();
    ids.faces.retain(|&i| keep[i as usize]);
    let mut flags = keep.into_iter();
    mesh.triangles.retain(|_| flags.next().unwrap());
}

fn compact(mesh: &mut Mesh, ids: &mut OriginalIds, log: &mut RepairLog, unused: bool) {
    let mut keep = if unused {
        used_vertices(mesh)
    } else {
        vec![true; mesh.vertices.len()]
    };
    if unused {
        // Welded vertices were referenced in the input, unlike surplus points.
        for &[removed, _] in &log.welded {
            keep[removed as usize] = true;
        }
        for (i, &used) in keep.iter().enumerate() {
            if !used {
                log.unused.push(i as u32);
            }
        }
    }
    for &[removed, _] in &log.welded {
        keep[removed as usize] = false;
    }
    let mut remap = vec![0u32; keep.len()];
    let mut out = 0;
    ids.vertices.retain(|&id| {
        let i = id as usize;
        remap[i] = out;
        out += u32::from(keep[i]);
        keep[i]
    });
    let mut flags = keep.into_iter();
    mesh.vertices.retain(|_| flags.next().unwrap());
    for v in mesh.triangles.iter_mut().flatten() {
        *v = remap[*v as usize];
    }
}

/// Solve face parity on the dual graph. Co-directed sides require different
/// flips. A contradiction is a non-orientable cycle, not a local patch.
fn orient(
    mesh: &mut Mesh,
    ids: &OriginalIds,
    log: &mut RepairLog,
    initial: Option<f64>,
) -> Result<(), GeometryError> {
    let twins = repair_pairs(mesh)?;
    let mut flips = vec![None; mesh.triangles.len()];
    flips[0] = Some(false);
    let mut stack = vec![0usize];
    while let Some(face) = stack.pop() {
        for i in 0..3 {
            let c = face * 3 + i;
            let twin = twins[c];
            let j = (twin / 3) as usize;
            let from = vertex(mesh, c as u32);
            let want = flips[face].unwrap() ^ (from == vertex(mesh, twin));
            match flips[j] {
                Some(known) if known != want => {
                    let mut vertices = [from, vertex(mesh, next_corner(c as u32))];
                    vertices.sort_unstable();
                    return Err(GeometryError::NonOrientable { vertices });
                }
                Some(_) => {}
                None => {
                    flips[j] = Some(want);
                    stack.push(j);
                }
            }
        }
    }
    let mixed = flips.contains(&Some(true));
    if mixed {
        for (tri, &flip) in mesh.triangles.iter_mut().zip(&flips) {
            if flip == Some(true) {
                tri.swap(1, 2);
            }
        }
    }
    let signed = match initial {
        Some(volume) if !mixed => volume,
        _ => screen_for_repair(mesh)?,
    };
    let reverse = signed < 0.;
    for (i, tri) in mesh.triangles.iter_mut().enumerate() {
        if reverse {
            tri.swap(1, 2);
        }
        if flips[i].unwrap() ^ reverse {
            log.flipped.push(ids.faces[i]);
        }
    }
    Ok(())
}
