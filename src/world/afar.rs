//! Simple forms for the distance in an area that is split into tiles. A tile
//! shows them from `AFAR` on, and the main scene in place of every tile that
//! is not loaded, so nobody sees one come or go.
use super::far::Far;
use super::{Batch, Job, Model};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use theo_geom::Vec3;
use theo_render::{Face, JoinedMesh, Library, Swatches};

/// Metres between the camera and the hull of a thing from which on it has its
/// simple form.
pub(super) const AFAR: f32 = 160.;
/// About one pixel there.
pub(super) const CELL: f64 = 0.2;
/// Smaller things are not drawn there, see `small` in world.gd.
pub(super) const SMALL: f64 = AFAR as f64 / 300.;
/// Leaves below this size give way to fewer and larger ones.
const LEAF: f64 = 0.7;
/// Bodies of one material from which on they count as leaves.
const MANY: usize = 40;
/// Bodies thinner than this can go where others hide them.
const THIN: f64 = 0.1;

/// Simple forms of the models that stand alone.
#[derive(Default)]
pub(super) struct Afar {
    pub models: BTreeSet<usize>,
    meshes: Vec<Arc<JoinedMesh>>,
}
impl Afar {
    /// For all batches of tiles that are no part of a building.
    pub fn new(
        job: &Job,
        models: &[Model],
        batches: &[Batch],
        library: &Library,
        far: &Far,
    ) -> Self {
        let land = super::godot::land(job, models, batches);
        let alone = batches.iter().enumerate().filter(|(i, b)| {
            far.of.get(*i).copied().flatten().is_none()
                && !land.contains(&b.model)
                && b.items.iter().any(|p| seen(models, p.model, p.scale))
        });
        let list: BTreeSet<_> = alone.map(|(_, b)| b.model).collect();
        let level = |i: usize| models[i].levels.iter().rfind(|l| l.distance <= AFAR);
        let meshes = theo_geom::try_parts(
            list.iter(),
            usize::MAX,
            |i| level(**i).map_or(0, |l| l.triangles),
            |_, i| {
                let old = level(*i).map_or(0, |l| l.mesh);
                let mut palette = Swatches::default();
                let faces = library.mesh(old).faces(&mut palette);
                // Pictures stay on their model.
                let new = faces.map(|f| Arc::new(JoinedMesh::painted(&palette, &simple(&f))));
                Ok::<_, std::convert::Infallible>(new.ok_or(old))
            },
        );
        let Ok(meshes) = meshes;
        let meshes = meshes.into_iter().map(|m| match m {
            Ok(m) => m,
            Err(old) => library.shared(old),
        });
        Self {
            meshes: meshes.collect(),
            models: list,
        }
    }
    /// The library of all simple forms: G and the number of the model, E and
    /// the number of the building in `far`.
    pub fn library(&self, far: &Far) -> Option<(Library, usize)> {
        let mut all = Library::default();
        for (i, m) in self.models.iter().zip(&self.meshes) {
            all.share(format!("G{i:03}"), m.clone());
        }
        for (i, m) in far.afar.iter().enumerate() {
            all.share(format!("E{i:03}"), m.clone());
        }
        let n = self.models.len() + far.afar.len();
        (n > 0).then_some((all, n))
    }
}
/// Whether a copy is drawn at this distance at all.
pub(super) fn seen(models: &[Model], i: usize, scale: f32) -> bool {
    let size = models[i].bounds.max - models[i].bounds.min;
    size.length() * f64::from(scale) >= SMALL
}

fn vector(p: [f32; 3]) -> Vec3 {
    Vec3::from_array(p.map(f64::from))
}
fn float(p: Vec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

/// A connected piece of one material.
struct Body {
    faces: Vec<Face>,
    ends: [Vec3; 2],
    area: f64,
}
impl Body {
    fn new(faces: Vec<Face>) -> Self {
        let mut ends = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        let mut area = 0.;
        for f in &faces {
            let q = f.corners.map(vector);
            for p in q {
                ends = [ends[0].min(p), ends[1].max(p)];
            }
            area += 0.5 * (q[1] - q[0]).cross(q[2] - q[0]).length();
        }
        Self { faces, ends, area }
    }
    fn long(&self) -> f64 {
        (self.ends[1] - self.ends[0]).length().max(1e-6)
    }
    /// Width of a rod with this length and surface.
    fn wide(&self) -> f64 {
        self.area / (std::f64::consts::PI * self.long())
    }
    fn grown(mut self, by: f64) -> Self {
        let middle = (self.ends[0] + self.ends[1]) * 0.5;
        let grow = |p: Vec3| middle + (p - middle) * by;
        for f in &mut self.faces {
            f.corners = f.corners.map(|p| float(grow(vector(p))));
        }
        self.ends = self.ends.map(grow);
        self.area *= by * by;
        self
    }
    /// Corners within a cell fall together.
    fn coarse(self) -> Vec<Face> {
        let cell = (self.long() / 2.2).clamp(0.6 * CELL, 2.5 * CELL);
        let size = self.ends[1] - self.ends[0];
        // A trunk keeps its thin top, which carries the crown.
        let sizes = if size.z > 4. * size.x.max(size.y) {
            [0.15 * CELL, 0.15 * CELL, 5. * CELL]
        } else {
            [cell; 3]
        };
        let key = |p: [f32; 3]| [0, 1, 2].map(|k| (f64::from(p[k]) / sizes[k]).round() as i32);
        let mut cells = HashMap::<_, (Vec3, Vec3, f64)>::new();
        for f in &self.faces {
            for (p, n) in f.corners.iter().zip(&f.normals) {
                let e = cells.entry(key(*p)).or_default();
                e.0 += vector(*p);
                e.1 += vector(*n);
                e.2 += 1.;
            }
        }
        let mut known = HashSet::new();
        let mut faces: Vec<Face> = vec![];
        let (mut kept, mut both) = (0., 0.);
        for mut f in self.faces {
            let keys = f.corners.map(key);
            if keys[0] == keys[1] || keys[1] == keys[2] || keys[2] == keys[0] {
                continue;
            }
            let q = keys.map(|k| cells[&k].0 / cells[&k].2);
            let flat = (q[1] - q[0]).cross(q[2] - q[0]);
            if flat.length() < 1e-6 {
                continue;
            }
            both += 0.5 * flat.length();
            // The back of a thin leaf is its front, which shows both sides.
            let mut same = keys;
            same.sort_unstable();
            if !known.insert(same) {
                continue;
            }
            kept += 0.5 * flat.length();
            let flat = flat.normalize();
            for (k, n) in f.normals.iter_mut().enumerate() {
                let soft = cells[&keys[k]].1.normalize_or_zero();
                let soft = if soft.dot(flat) > 0.5 { soft } else { flat };
                *n = float(soft).map(|v| (v * 64.).round() / 64.);
            }
            f.corners = q.map(float);
            faces.push(f);
        }
        if kept == 0. {
            return faces;
        }
        // Leaves lose their tips, so the rest covers as much as before.
        let by = (self.area / both).sqrt().clamp(1., 1.6);
        if self.ends[1].distance(self.ends[0]) > 4. {
            return faces;
        }
        Self::new(faces).grown(by).faces
    }
}

fn bodies(faces: &[Face]) -> Vec<Body> {
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let mut points = HashMap::new();
    let mut root: Vec<usize> = vec![];
    let mut first = vec![];
    for f in faces {
        let at = f.corners.map(|p| {
            let key = (f.material, p.map(|v| (v * 2000.).round() as i32));
            *points.entry(key).or_insert_with(|| {
                root.push(root.len());
                root.len() - 1
            })
        });
        for k in 1..3 {
            let (a, b) = (find(&mut root, at[0]), find(&mut root, at[k]));
            root[a.max(b)] = a.min(b);
        }
        first.push(at[0]);
    }
    let mut number = HashMap::new();
    let mut lists: Vec<Vec<Face>> = vec![];
    for (f, at) in faces.iter().zip(first) {
        let next = lists.len();
        let i = *number.entry(find(&mut root, at)).or_insert(next);
        if i == next {
            lists.push(vec![]);
        }
        lists[i].push(*f);
    }
    lists.into_iter().map(Body::new).collect()
}

/// A model with fewer faces that covers the same pixels from far away.
fn simple(faces: &[Face]) -> Vec<Face> {
    if faces.len() <= 40 {
        return faces.to_vec();
    }
    let mut all = bodies(faces);
    let whole: f64 = all.iter().map(|b| b.area).sum();
    // Twigs and rods inside of a crown. A bare tree is made of them.
    let thin = |b: &Body| b.wide() < THIN;
    if all.iter().filter(|b| thin(b)).map(|b| b.area).sum::<f64>() < 0.2 * whole {
        all.retain(|b| !thin(b));
    }
    let mut kinds = HashMap::<usize, Vec<f64>>::new();
    for b in &all {
        let list = kinds.entry(b.faces[0].material).or_default();
        list.push(b.long());
    }
    // One leaf for many, as large as all of them.
    let mut every = HashMap::new();
    for (m, mut sizes) in kinds {
        sizes.sort_by(f64::total_cmp);
        let usual = sizes[sizes.len() / 2];
        if sizes.len() >= MANY && usual < LEAF {
            let most = (sizes.len() / MANY * 2).max(1);
            every.insert(m, ((LEAF / usual).powi(2).round() as usize).clamp(1, most));
        }
    }
    let mut count = HashMap::<usize, usize>::new();
    let mut result = vec![];
    for b in all {
        let m = b.faces[0].material;
        let n = every.get(&m).copied().unwrap_or(1);
        let i = count.entry(m).or_default();
        *i += 1;
        if *i % n == n / 2 {
            result.extend(b.grown((n as f64).sqrt()).coarse());
        }
    }
    if result.is_empty() {
        faces.to_vec()
    } else {
        result
    }
}
