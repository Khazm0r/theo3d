//! Two faces of different materials in one plane. An engine cannot decide
//! which of them is in front, and the picture flickers.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Planes closer than this are one for a depth buffer.
const SAME: f64 = 3e-4;
/// Smallest face, smallest shared piece of two of them and smallest shared
/// area of two parts in square metres.
const FACE: f64 = 0.004;
const PIECE: f64 = 1e-4;
const AREA: f64 = 0.05;
/// Faces of one scene. More of them raise the smallest size.
const FACES: usize = 400_000;
/// Things that one worker looks at.
const SHARE: usize = 256;
/// Pairs of one scene.
const WORK: usize = 5_000_000;

struct Face {
    p: [Vec3; 3],
    normal: Vec3,
    item: usize,
    part: usize,
    /// Number of its material, equal ones cannot flicker.
    paint: u32,
}
type Outline = Vec<[f64; 2]>;

/// Number of the material of each part of a model, the same for equal names.
fn paints<'a>(
    job: &'a Job,
    model: &Model,
    k: usize,
    names: &mut HashMap<&'a str, u32>,
) -> Vec<u32> {
    let list = job.prototypes[k].look.as_ref().map(|l| &l.materials);
    let find = |id: &str| {
        let hits = |s: &String| match s.strip_suffix('*') {
            Some(head) => id.starts_with(head),
            None => id == s,
        };
        let mats = list?;
        let own = mats
            .iter()
            .position(|m| m.parts.as_ref().is_some_and(|p| p.iter().any(hits)));
        own.or_else(|| mats.iter().position(|m| m.parts.is_none()))
    };
    let parts = model.source.parts().iter();
    parts
        .map(|p| {
            let paint = find(&p.id).and_then(|i| list?.get(i)?.name.as_deref());
            let next = names.len() as u32;
            *names.entry(paint.unwrap_or("")).or_insert(next)
        })
        .collect()
}

fn area(o: &[[f64; 2]]) -> f64 {
    let n = o.len();
    let sum: f64 = (0..n)
        .map(|i| o[i][0] * o[(i + 1) % n][1] - o[(i + 1) % n][0] * o[i][1])
        .sum();
    0.5 * sum
}
/// The common part of two triangles that run counterclockwise.
fn meet(a: &[[f64; 2]; 3], b: &[[f64; 2]; 3]) -> Outline {
    let mut out: Outline = a.to_vec();
    for i in 0..3 {
        let (p, q) = (b[i], b[(i + 1) % 3]);
        let side = |r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let old = std::mem::take(&mut out);
        for (k, &r) in old.iter().enumerate() {
            let s = old[(k + 1) % old.len()];
            let (u, v) = (side(r), side(s));
            if u >= 0. {
                out.push(r);
            }
            if (u > 0. && v < 0.) || (u < 0. && v > 0.) {
                let t = u / (u - v);
                out.push([r[0] + t * (s[0] - r[0]), r[1] + t * (s[1] - r[1])]);
            }
        }
        if out.len() < 3 {
            return vec![];
        }
    }
    out
}

pub(super) fn inspect(scene: &Scene<'_>) -> Vec<Finding> {
    let input = scene.input;
    let mut names = HashMap::new();
    let paints: Vec<_> = (input.models.iter().enumerate())
        .map(|(k, m)| paints(input.job, m, k, &mut names))
        .collect();
    // Large faces of each model in its own coordinates.
    let mut size = FACE;
    // The things of the author come first. Whatever lies in no plane of them
    // is finished work of the catalog and not worth a look.
    let (faces, own) = loop {
        let mut list = vec![];
        collect(scene, &paints, size, true, &mut list);
        let own = list.len();
        if own > 0 {
            collect(scene, &paints, size, false, &mut list);
        }
        if list.len() <= FACES {
            break (list, own);
        }
        size *= 4.;
    };
    // Planes by direction and distance from the origin, in neighbouring bins.
    let mut planes = HashMap::<[i64; 6], Vec<u32>>::new();
    let whole = input.bounds.max - input.bounds.min;
    let square = 2f64.max(whole.max_element() / 48.);
    let bin = |x: f64, w: f64| (x / w).floor() as i64;
    for (i, f) in faces.iter().enumerate() {
        let n = f.normal;
        let d = n.dot(f.p[0]);
        let [a, b, c] = [n.x, n.y, n.z].map(|v| (v * 200.).round() as i64);
        // Along the plane in squares, by the two flatter axes.
        let axis = n.abs().max_position();
        let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        let lo = f.p[0].min(f.p[1]).min(f.p[2]);
        let hi = f.p[0].max(f.p[1]).max(f.p[2]);
        let near = bin(d + 0.5 * SAME * 4., SAME * 4.);
        for w in [near - 1, near] {
            for x in bin(lo[u], square)..=bin(hi[u], square) {
                for y in bin(lo[v], square)..=bin(hi[v], square) {
                    let key = [a, b, c, w, x, y];
                    if i < own {
                        planes.entry(key).or_default().push(i as u32);
                    } else if let Some(list) = planes.get_mut(&key) {
                        list.push(i as u32);
                    }
                }
            }
        }
    }
    let mixed = |l: &[u32]| {
        l.iter()
            .any(|i| faces[*i as usize].paint != faces[l[0] as usize].paint)
    };
    let mut bins: Vec<_> = planes.into_iter().filter(|p| mixed(&p.1)).collect();
    bins.sort_unstable_by_key(|b| b.0);
    // Shared area of two parts with the place of its largest piece. Two faces
    // can meet in several bins and count once.
    let mut parts = BTreeMap::<_, (f64, f64, Vec3, [u32; 2])>::new();
    let mut seen = HashSet::new();
    let mut work = 0usize;
    'all: for (_, list) in &bins {
        for (k, &i) in list.iter().enumerate() {
            let a = &faces[i as usize];
            for &j in &list[k + 1..] {
                work += 1;
                if work > WORK {
                    break 'all;
                }
                let b = &faces[j as usize];
                if a.paint == b.paint
                    || i as usize >= own
                    || (a.item, a.part) == (b.item, b.part)
                    || a.item == b.item && !scene.written(a.item)
                    || a.normal.dot(b.normal) < 0.99999
                    || (a.normal.dot(b.p[0] - a.p[0])).abs() > SAME
                {
                    continue;
                }
                let key = [a.item, a.part, b.item, b.part];
                if parts.get(&key).is_some_and(|f| f.0 > 0.5) {
                    continue;
                }
                let u = a.normal.any_orthonormal_vector();
                let v = a.normal.cross(u);
                let flat = |f: &Face| f.p.map(|p| [(p - a.p[0]).dot(u), (p - a.p[0]).dot(v)]);
                let shared = meet(&flat(a), &flat(b));
                let size = area(&shared);
                if size < PIECE || !seen.insert([i, j]) {
                    continue;
                }
                let n = shared.len() as f64;
                let [x, y] = shared
                    .iter()
                    .fold([0.; 2], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
                let at = a.p[0] + u * x + v * y;
                if !scene.shown(at, a.normal) {
                    continue;
                }
                let old = parts.entry(key).or_insert((0., 0., at, [i, j]));
                old.0 += size;
                if size > old.1 {
                    (old.1, old.2) = (size, at);
                }
            }
        }
    }
    // Copies of the same two things are one finding.
    let mut found = BTreeMap::<_, (f64, Vec3)>::new();
    for (size, _, at, [i, j]) in parts.into_values().filter(|p| p.0 >= AREA) {
        let key = scene.pair(&faces[i as usize], &faces[j as usize]);
        let old = found.entry(key).or_insert((0., at));
        if size > old.0 {
            *old = (size, at);
        }
    }
    found
        .into_iter()
        .map(|((line, near, model, other), (size, at))| {
            let fix = if model == other {
                "two materials share one plane and flicker, move one of them by 0.005".to_owned()
            } else {
                format!("{model} and {other} share one plane and flicker, move one by 0.005")
            };
            Finding {
                near: (near != line).then_some(near),
                model,
                size: vec![size],
                ..Finding::new("flicker", at, line, fix)
            }
        })
        .collect()
}

/// Faces of the things of the author or of everything else.
fn collect(scene: &Scene<'_>, paints: &[Vec<u32>], size: f64, own: bool, list: &mut Vec<Face>) {
    let all = scene.input.facts.all;
    let count = scene.items.len();
    let found = AtomicUsize::new(0);
    let parts = (0..count.div_ceil(SHARE)).map(|k| k * SHARE..((k + 1) * SHARE).min(count));
    let make = |_, range: std::ops::Range<usize>| {
        let mut list = vec![];
        let own = |i: &Item<'_>| own == (all || !i.frame);
        gather(scene, paints, size, range, &own, &found, &mut list);
        Ok::<_, std::convert::Infallible>(list)
    };
    let made = theo_geom::try_parts(parts, count * 50, |_| 1, make).unwrap_or_else(|e| match e {});
    made.into_iter().for_each(|mut part| list.append(&mut part));
}
fn gather(
    scene: &Scene<'_>,
    paints: &[Vec<u32>],
    size: f64,
    range: std::ops::Range<usize>,
    own: &dyn Fn(&Item<'_>) -> bool,
    found: &AtomicUsize,
    list: &mut Vec<Face>,
) {
    for (item, i) in range.clone().zip(&scene.items[range]) {
        if i.ground || !i.built || !own(i) {
            continue;
        }
        let model = &scene.input.models[i.place.model];
        let least = size / f64::from(i.place.scale).powi(2);
        let floor = model.bounds.min.z + 1e-3;
        for (part, p) in model.source.parts().iter().enumerate() {
            let b = p.solid.metrics().bounds;
            let s = b.max - b.min;
            if s.x * s.y + s.y * s.z + s.z * s.x < least {
                continue;
            }
            let mesh = p.solid.mesh();
            let before = list.len();
            for t in &mesh.triangles {
                let p = t.map(|i| mesh.vertices[i as usize]);
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                let twice = n.length();
                // Nobody sees what stands on the ground from below.
                if twice < 2. * least || n.z < -0.9 * twice && p[0].z < floor {
                    continue;
                }
                let p = p.map(|p| i.place.transform(p));
                let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
                list.push(Face {
                    p,
                    normal,
                    item,
                    part,
                    paint: paints[i.place.model][part],
                });
            }
            // Too many of all workers together, whichever of them are there.
            let new = list.len() - before;
            if found.fetch_add(new, Relaxed) + new > FACES {
                return;
            }
        }
    }
}

impl Scene<'_> {
    /// Its shapes stand in the script. Those of the catalog share one line.
    fn written(&self, item: usize) -> bool {
        let from = self.input.origins.get(self.items[item].place.model);
        self.input.facts.all || from.is_some_and(|o| o.parts.iter().any(|p| p.line != o.line))
    }
    fn pair(&self, a: &Face, b: &Face) -> (usize, usize, String, String) {
        let get = |f: &Face| {
            let i = &self.items[f.item];
            let from = self.input.origins.get(i.place.model);
            // Two parts of one thing by their shapes, two things by their places.
            let own = from.filter(|_| a.item == b.item);
            let own = own.and_then(|o| o.parts.get(f.part)).map(|p| p.line);
            (own.unwrap_or(i.line), self.name(i))
        };
        let (mut p, mut q) = (get(a), get(b));
        if p > q {
            std::mem::swap(&mut p, &mut q);
        }
        (p.0, q.0, p.1, q.1)
    }
    /// Free space in front of a face, not the inside of a neighbour.
    fn shown(&self, at: Vec3, normal: Vec3) -> bool {
        // Nobody looks at the lower side of what lies on the ground.
        let below = normal.z < -0.7;
        if below && at.z < self.input.bounds.min.z + 0.3 {
            return false;
        }
        let free = if below { 0.3 } else { 0.02 };
        self.probe
            .cast(at + normal * 0.002, normal)
            .is_none_or(|h| h.normal.dot(normal) < 0. && h.distance > free)
    }
}
