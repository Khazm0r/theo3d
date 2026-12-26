//! Placements that refer to a copy already there, and blocks that repeat.
//! Both are resolved here, so world v1 only ever sees plain positions.
use super::distribution::{Layout, Placement};
use super::*;
use crate::world::MAX_INSTANCES;

const SIDES: [(&str, Side); 6] = [
    ("right", Side::Right),
    ("left", Side::Left),
    ("front", Side::Front),
    ("behind", Side::Behind),
    ("on", Side::On),
    ("under", Side::Under),
];
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Right,
    Left,
    Front,
    Behind,
    On,
    Under,
}
impl Side {
    fn upright(self) -> bool {
        matches!(self, Self::On | Self::Under)
    }
}
/// How a copy was placed. Kept to correct copies in a repeated block whose
/// variants differ in size from the first ones.
#[derive(Clone, Copy)]
pub(super) struct Relation {
    to: usize,
    side: Side,
    gap: f64,
    /// Direction of the axes the copy was placed along.
    yaw: f64,
}
/// A block that is still open.
pub(super) struct Repeat {
    pub line: usize,
    first: usize,
    count: usize,
    by: Vec3,
    turn: f64,
    about: Vec3,
}

/// Sine and cosine. Quarter turns stay exact.
fn angle(degrees: f64) -> (f64, f64) {
    let d = degrees.rem_euclid(360.);
    match d {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        _ => libm::sincos(d.to_radians()),
    }
}
fn rotate((s, c): (f64, f64), p: Vec3) -> Vec3 {
    Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
}
pub(super) fn spin(degrees: f64, p: Vec3) -> Vec3 {
    rotate(angle(degrees), p)
}
/// Nanometres are enough and keep the written positions short.
pub(super) fn tidy(p: Vec3) -> Vec3 {
    Vec3::from_array(p.to_array().map(|x| (x * 1e9).round() / 1e9 + 0.))
}

/// The true extent of a model for any yaw: height and convex outline in XY.
pub(super) struct Outline {
    triangles: usize,
    z: [f64; 2],
    hull: Vec<[f64; 2]>,
    /// Corners without a turn, as every target is measured.
    still: [Vec3; 2],
}
impl Outline {
    fn new(scenes: &[theo_io::Scene]) -> Self {
        let mut z = [f64::INFINITY, f64::NEG_INFINITY];
        let mut points = vec![];
        let triangles = scenes.iter().map(|s| s.size().triangles).sum();
        for part in scenes.iter().flat_map(theo_io::Scene::parts) {
            for p in &part.solid.mesh().vertices {
                z = [z[0].min(p.z), z[1].max(p.z)];
                points.push([p.x, p.y]);
            }
        }
        points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        points.dedup();
        let mut hull: Vec<[f64; 2]> = vec![];
        for pass in 0..2 {
            let start = hull.len();
            for &p in &points {
                while hull.len() > start + 1 {
                    let [a, b] = [hull[hull.len() - 2], hull[hull.len() - 1]];
                    if (b[0] - a[0]) * (p[1] - a[1]) > (b[1] - a[1]) * (p[0] - a[0]) {
                        break;
                    }
                    hull.pop();
                }
                hull.push(p);
            }
            if pass == 0 {
                points.reverse();
            }
        }
        let mut outline = Self {
            triangles,
            z,
            hull,
            still: [Vec3::ZERO; 2],
        };
        outline.still = outline.extent(0., 1.);
        outline
    }
    fn extent(&self, yaw: f64, scale: f64) -> [Vec3; 2] {
        let mut lo = Vec3::splat(f64::INFINITY);
        let mut hi = -lo;
        let turn = angle(yaw);
        for &[x, y] in &self.hull {
            let p = rotate(turn, Vec3::new(x, y, 0.));
            lo = lo.min(p);
            hi = hi.max(p);
        }
        (lo.z, hi.z) = (self.z[0], self.z[1]);
        [lo * scale, hi * scale]
    }
}
/// Outlines with the prototypes they were measured from. An interactive
/// revision compares these before it takes one over.
pub(super) type Outlines = BTreeMap<String, (Vec<Arc<RawValue>>, Arc<Outline>)>;

impl State {
    fn outline(&mut self, index: usize) -> Result<Arc<Outline>> {
        let p = &self.layout.members[index];
        let id = p.variant.as_ref().unwrap_or(&p.id);
        if let Some((_, known)) = self.templates.1.get(id) {
            return Ok(known.clone());
        }
        let id = id.clone();
        let names = &self.aliases[&id];
        let models = &self.locations.models;
        let sources: Vec<_> = (models.iter().zip(&self.prototypes))
            .filter(|(m, _)| names.contains(&m.id))
            .map(|(_, data)| data.clone())
            .collect();
        let old = self.previous.1.remove(&id).filter(|(data, _)| {
            data.len() == sources.len()
                && data.iter().zip(&sources).all(|(a, b)| a.get() == b.get())
        });
        let outline = match old {
            Some((_, outline)) => outline,
            None => {
                let mut scenes = vec![];
                // All measured models share the budget of the finished world.
                let known = self.templates.1.values();
                let mut used = known.map(|(_, o)| o.triangles).sum::<usize>();
                for (name, data) in names.iter().zip(&sources) {
                    let scene = crate::game::prototype::solid(data.get(), used).map_err(|e| {
                        let e = e.detail("prototype", name.clone());
                        self.locations.explain(e, false)
                    })?;
                    used += scene.size().triangles;
                    scenes.push(scene);
                }
                Arc::new(Outline::new(&scenes))
            }
        };
        self.templates.1.insert(id, (sources, outline.clone()));
        Ok(outline)
    }

    /// From the anchor of the target to the anchor of a related copy, along
    /// the axes of the target.
    fn offset(&mut self, index: usize) -> Result<Vec3> {
        let p = &self.layout.members[index];
        let Relation { to, side, gap, yaw } = p.relation.expect("related copy");
        let (own, scale) = (p.yaw - yaw, p.scale);
        let size = self.layout.members[to].scale;
        let (base, copy) = (self.outline(to)?, self.outline(index)?);
        // A point costs much less than one step of `scatter`.
        self.layout.spend(1 + copy.hull.len() / 8)?;
        let [a, b] = base.still.map(|p| p * size);
        let [c, d] = copy.extent(own, scale);
        let mut at = ((a + b) - (c + d)) * 0.5;
        if !side.upright() {
            at.z = a.z - c.z;
        }
        match side {
            Side::Right => at.x = b.x + gap - c.x,
            Side::Left => at.x = a.x - gap - d.x,
            Side::Front => at.y = a.y - gap - d.y,
            Side::Behind => at.y = b.y + gap - c.y,
            Side::On => at.z = b.z + gap - c.z,
            Side::Under => at.z = a.z - gap - d.z,
        }
        Ok(at)
    }

    /// Terrain below a copy with snap=true.
    fn rise(&self, index: usize) -> Result<f64> {
        let p = &self.layout.members[index];
        if !p.snap {
            return Ok(0.);
        }
        let ground = self.job.get("ground").ok_or_else(|| {
            error(format!(
                "put ground above this line, {} has snap=true",
                p.id
            ))
        })?;
        crate::world::height(
            ground,
            &self.layout.water,
            self.seed,
            p.at.to_array().map(|x| x as f32),
        )
    }

    fn defined(&self, id: &str) -> Result<()> {
        if !self.aliases.contains_key(id) {
            return Err(error(format!("define model {id} before using it")));
        }
        Ok(())
    }

    pub(super) fn place(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        if cmd == "clear" {
            return self.layout.command(cmd, w, self.seed);
        }
        self.defined(w.clone().name()?)?;
        if cmd != "move" {
            self.meant(w)?;
        }
        // The catalog draws copies of one thing in a few variants.
        let looks: Vec<_> = w
            .pop("look")
            .map_or(vec![], |s| s.split('/').map(str::to_owned).collect());
        for name in &looks {
            self.defined(name)?;
        }
        let first = self.layout.members.len();
        let mut links = SIDES
            .iter()
            .filter_map(|&(key, side)| Some((key, side, w.pop(key)?)));
        let Some((key, side, target)) = links.next() else {
            self.layout.command(cmd, w, self.seed)?;
            if !looks.is_empty() && cmd != "move" {
                for (i, p) in self.layout.members[first..].iter_mut().enumerate() {
                    p.variant = Some(looks[i % looks.len()].clone());
                }
            }
            return Ok(());
        };
        if let Some((other, ..)) = links.next() {
            return Err(error(format!("use either {key}= or {other}=, not both")));
        }
        if cmd != "put" {
            return Err(error(format!("{key}= works with put, not with {cmd}")));
        }
        let id = w.name()?;
        if w.has() {
            return Err(error(format!("use a position or {key}=, not both")));
        }
        self.relate(id, key, side, target, looks.first().cloned(), w)
    }

    fn relate(
        &mut self,
        id: &str,
        key: &str,
        side: Side,
        target: &str,
        look: Option<String>,
        w: &mut Words<'_>,
    ) -> Result<()> {
        let (name, number) = match target.split_once(':') {
            Some((name, n)) => (ident(name)?, Some(count(n, MAX_INSTANCES)?)),
            None => (ident(target)?, None),
        };
        // `put` defines a catalog model, a target has to stand there already.
        if !crate::script::catalog::listed(name) {
            self.defined(name)?;
        }
        let to = self.layout.find(name, number)?.ok_or_else(|| {
            error(match number {
                Some(n) if n > 1 => format!("missing {name} placement {n}"),
                _ => format!("place {name} before using {key}={name}"),
            })
        })?;
        let gap = w.limited_len("gap", 0., -65536., 65536.)?;
        let shift = w.position("shift", Vec3::ZERO)?;
        let snap = w.switch("snap")?;
        let mut p = Placement::new(id, Vec3::ZERO, w)?;
        p.variant = look;
        let base = &self.layout.members[to];
        // A neighbour of a copy on terrain stands on the terrain as well.
        p.snap = base.snap && !side.upright() && snap != Some(false);
        if snap == Some(true) && !p.snap {
            return Err(error(format!("with {key}= the height comes from {name}")));
        }
        let (at, yaw) = (base.at, base.yaw);
        p.yaw += yaw;
        p.relation = Some(Relation { to, side, gap, yaw });
        let snapped = p.snap;
        let index = self.layout.members.len();
        self.layout.put(p)?;
        self.layout.assign(&self.families, self.seed);
        let mut at = at + spin(yaw, self.offset(index)? + shift);
        if !snapped {
            at.z += self.rise(to)?;
        }
        self.layout.members[index].at = tidy(at);
        self.layout.members[index].check()
    }

    pub(super) fn repeat(&mut self, w: &mut Words<'_>, line: usize) -> Result<()> {
        let count = w.length(MAX_INSTANCES)?;
        let by = w.position("by", Vec3::ZERO)?;
        let turn = w.opt("turn", 0.)?;
        if by == Vec3::ZERO && turn == 0. {
            return Err(error("repeat needs by=x,y or turn=degrees"));
        }
        self.repeats.push(Repeat {
            line,
            first: self.layout.members.len(),
            count,
            by,
            turn,
            about: w.position("about", Vec3::ZERO)?,
        });
        Ok(())
    }

    /// The end of a block. Its copies keep their relations among each other.
    pub(super) fn copies(&mut self, block: &Repeat) -> Result<()> {
        let Repeat { first, count, .. } = *block;
        let end = self.layout.members.len();
        if first == end {
            return Err(error("repeat has no placement"));
        }
        self.layout.assign(&self.families, self.seed);
        for i in 1..count {
            let turn = block.turn * i as f64;
            let base = self.layout.members.len();
            let mut drift: Vec<Vec3> = Vec::with_capacity(end - first);
            for old in first..end {
                let mut p = self.layout.members[old].clone();
                p.at = tidy(block.about + spin(turn, p.at - block.about) + block.by * i as f64);
                p.yaw += turn;
                if self.families.contains_key(&p.id) {
                    p.variant = None;
                }
                if let Some(r) = &mut p.relation {
                    r.yaw += turn;
                    if r.to >= first {
                        r.to = r.to - first + base;
                    }
                }
                let new = self.layout.members.len();
                self.layout.put(p)?;
                self.layout.assign(&self.families, self.seed);
                let d = self.drift(old, new, base, &drift)?;
                if d != Vec3::ZERO {
                    let p = &mut self.layout.members[new];
                    p.at = tidy(p.at + d);
                    p.check()?;
                }
                drift.push(d);
            }
        }
        Ok(())
    }

    /// Other variants have other sizes and another place has other terrain.
    /// Without either a copy follows its block exactly.
    fn drift(&mut self, old: usize, new: usize, base: usize, done: &[Vec3]) -> Result<Vec3> {
        let list = &self.layout.members;
        let (Some(a), Some(b)) = (list[old].relation, list[new].relation) else {
            return Ok(Vec3::ZERO);
        };
        let inside = b.to >= base;
        let mut d = if inside {
            done[b.to - base]
        } else {
            Vec3::ZERO
        };
        let floats = inside && list[b.to].snap && !list[new].snap;
        if list[old].variant != list[new].variant || list[a.to].variant != list[b.to].variant {
            d += spin(b.yaw, self.offset(new)? - self.offset(old)?);
        }
        if floats {
            d.z += self.rise(b.to)? - self.rise(a.to)?;
        }
        Ok(d)
    }
}
impl Layout {
    fn find(&mut self, id: &str, number: Option<usize>) -> Result<Option<usize>> {
        self.spend(self.members.len())?;
        let mut found = (0..self.members.len()).filter(|&i| self.members[i].id == id);
        Ok(match number {
            Some(n) => found.nth(n - 1),
            None => found.next_back(),
        })
    }
}
