use super::relation::{Relation, spin, tidy};
use super::stand::{Body, Stand};
use super::{
    BTreeMap, Diagnostic, Result, Rng, Unit, Value, Vec3, Words, count, error, json, point, seed,
    to_seed,
};
use crate::generate::basin::{Waters, noise};
use crate::generate::{plots::Plots, relief::smooth};
use crate::world::MAX_INSTANCES;
use std::collections::BTreeSet;
type Names = BTreeMap<String, Vec<String>>;

#[derive(Clone)]
pub(super) struct Placement {
    pub id: String,
    pub at: Vec3,
    pub yaw: f64,
    pub scale: f64,
    pub snap: bool,
    spacing: f64,
    /// The member of a family, once it is drawn.
    pub variant: Option<String>,
    pub relation: Option<Relation>,
    /// Line of the script, 0 until it is placed.
    pub line: usize,
}
impl Placement {
    pub fn new(id: &str, at: Vec3, w: &mut Words<'_>) -> Result<Self> {
        Ok(Self {
            id: id.to_owned(),
            at,
            yaw: w.opt("yaw", 0.)?,
            scale: w.size("scale", 1.)?,
            snap: w.flag("snap")?,
            spacing: w.limited_len("spacing", 0., 0., 65536.)?,
            variant: None,
            relation: None,
            line: 0,
        })
    }
    /// A copy that something else than a line of the script places.
    pub fn fixed(id: &str, at: Vec3, yaw: f64, line: usize) -> Self {
        Self {
            id: id.to_owned(),
            at,
            yaw,
            scale: 1.,
            snap: false,
            spacing: 0.,
            variant: None,
            relation: None,
            line,
        }
    }
    pub fn check(&self) -> Result<()> {
        if self.at.abs().max_element() > 1_000_000.
            || self.yaw.abs() > 360_000.
            || !(0.001..=1000.).contains(&self.scale)
        {
            return Err(error("placement, rotation or scale out of bounds"));
        }
        Ok(())
    }
}
/// A shuffle bag: the random numbers, what is left and the last draw.
type Bag = (Rng, Vec<usize>, usize);
#[derive(Default)]
pub(super) struct Layout {
    /// Line of the current instruction.
    pub line: usize,
    pub members: Vec<Placement>,
    bags: BTreeMap<String, Bag>,
    assigned: usize,
    clear: Vec<[f64; 4]>,
    /// Paths of the ground stay free of scattered copies.
    pub ways: Vec<super::ground::Way>,
    work: usize,
    counts: BTreeMap<String, u32>,
    /// Nothing is scattered into lakes and rivers.
    pub water: Waters,
    /// A desert, swamp, coast or volcano below everything.
    pub land: Option<super::land::Known>,
    /// Nor into buildings. Names that lost a copy to them.
    pub plots: Plots,
    pub skipped: BTreeSet<String>,
    /// Nor between crops.
    pub fields: Vec<super::field::Field>,
    /// Size of the trees by name, and the pieces of all fences.
    pub bodies: BTreeMap<String, Body>,
    pub fences: Vec<[f64; 2]>,
    /// Lines with `groves=` or `where=` that found less room than they need.
    pub fewer: Vec<Value>,
    /// The trees of an ancient forest stand on wide roots.
    rooted: bool,
}
fn inside([x0, y0, x1, y1]: [f64; 4], p: Vec3) -> bool {
    p.x >= x0 && p.y >= y0 && p.x <= x1 && p.y <= y1
}
fn rect(text: &str, unit: Unit) -> Result<[f64; 4]> {
    let r = unit.list(text)?;
    if r[0] >= r[2] || r[1] >= r[3] {
        return Err(error("expected xmin,ymin,xmax,ymax"));
    }
    Ok(r)
}
/// Scales and angles pass Unit::Metre, which reads plain numbers.
fn interval(s: &str, unit: Unit) -> Result<[f64; 2]> {
    let [a, b] = if s.contains(',') {
        unit.list(s)?
    } else {
        [unit.len(s)?; 2]
    };
    if a > b {
        return Err(error("expected min,max in increasing order"));
    }
    Ok([a, b])
}
/// So many copies `where=` finds at least.
const SOME: usize = 4;
/// Why a place is not taken, in the order of the questions.
const WHY: [&str; 6] = [
    "are kept free",
    "lie between the groves",
    "are too close to water",
    "do not suit where=",
    "belong to buildings, fields and paths",
    "are too close to trees, boulders and fences",
];
impl Layout {
    /// `where=dry` of a line that scatters over a landscape with a `kind`.
    fn wanted(&self, w: &mut Words<'_>) -> Result<Option<super::land::On>> {
        let word = w.pop("where");
        if word.is_some() && self.land.is_none() {
            let why = "where= needs a landscape with a kind, such as landscape 300,300 kind=desert";
            return Err(error(why).detail("option", "where"));
        }
        word.map(super::land::On::read).transpose()
    }
    pub fn spend(&mut self, n: usize) -> Result<()> {
        self.work += n;
        if self.work > 25_000_000 {
            return Err(Diagnostic::limit("placement_work", 25_000_000));
        }
        Ok(())
    }
    fn built(&mut self, id: &str, at: Vec3, gap: f64) -> bool {
        let hit = self.plots.covers(at.x, at.y, gap);
        if hit && !self.skipped.contains(id) {
            self.skipped.insert(id.to_owned());
        }
        hit
    }
    pub fn put(&mut self, mut p: Placement) -> Result<()> {
        if self.members.len() >= MAX_INSTANCES {
            return Err(Diagnostic::limit("instances", MAX_INSTANCES));
        }
        p.check()?;
        // A repeat copies placements of other lines.
        if p.line == 0 {
            p.line = self.line;
        }
        self.members.push(p);
        Ok(())
    }
    pub fn command(&mut self, cmd: &str, w: &mut Words<'_>, sd: u32) -> Result<()> {
        if cmd == "clear" {
            if self.clear.len() >= 128 {
                return Err(Diagnostic::limit("clear", 128));
            }
            self.clear.push(rect(w.next("a rectangle")?, w.unit)?);
            return Ok(());
        }
        let id = w.name()?;
        match cmd {
            "put" => {
                let p = Placement::new(id, w.place()?, w)?;
                // The old roots of a forest give way to a house.
                if id == "ThVault" {
                    self.rooted = true;
                    if self.built(id, p.at, 4. * p.scale) {
                        return Ok(());
                    }
                }
                self.put(p)
            }
            "row" => {
                let n = w.length(MAX_INSTANCES)?;
                let start = w.place()?;
                let by = w.place()?;
                let rot = w.opt("turn", 0.)?;
                let p = Placement::new(id, start, w)?;
                for i in 0..n {
                    self.put(Placement {
                        id: p.id.clone(),
                        at: start + by * (i as f64),
                        yaw: p.yaw + rot * (i as f64),
                        ..p.clone()
                    })?;
                }
                Ok(())
            }
            "grid" => {
                let (nx, ny) = w
                    .next("a grid like 4,3")?
                    .split_once(',')
                    .ok_or_else(|| error("expected two counts like 4,3"))?;
                let [nx, ny] = [count(nx, MAX_INSTANCES)?, count(ny, MAX_INSTANCES)?];
                let mut start = w.place()?;
                let [dx, dy] = w.unit.list(w.next("a step x,y")?)?;
                if w.flag("center")? {
                    start.x -= dx * (nx - 1) as f64 / 2.;
                    start.y -= dy * (ny - 1) as f64 / 2.;
                }
                let p = Placement::new(id, start, w)?;
                for i in 0..nx * ny {
                    let step = Vec3::new(dx * (i % nx) as f64, dy * (i / nx) as f64, 0.);
                    self.put(Placement {
                        at: tidy(start + step),
                        ..p.clone()
                    })?;
                }
                Ok(())
            }
            "ring" => {
                let n = w.length(MAX_INSTANCES)?;
                let center = w.place()?;
                let radius = Vec3::new(w.dim()?, 0., 0.);
                let from = w.opt("from", 0.)?;
                let arc = w.limited("arc", 360., -360., 360.)?;
                let p = Placement::new(id, center, w)?;
                for i in 0..n {
                    // Only an open arc has two ends. One copy sits halfway.
                    let share = if arc.abs() == 360. {
                        i as f64 / n as f64
                    } else if n == 1 {
                        0.5
                    } else {
                        i as f64 / (n - 1) as f64
                    };
                    let angle = from + arc * share;
                    self.put(Placement {
                        at: tidy(center + spin(angle, radius)),
                        // The front of a model is -Y. It faces the middle.
                        yaw: angle - 90. + p.yaw,
                        ..p.clone()
                    })?;
                }
                Ok(())
            }
            "move" => {
                let n = w.length(MAX_INSTANCES)?;
                let by = w.place()?;
                self.spend(self.members.len())?;
                let p = self
                    .members
                    .iter_mut()
                    .filter(|p| p.id == id)
                    .nth(n - 1)
                    .ok_or_else(|| error(format!("missing {id} placement {n}")))?;
                p.at += by;
                p.yaw += w.opt("turn", 0.)?;
                p.scale *= w.size("factor", 1.)?;
                if p.at.abs().max_element() > 1_000_000.
                    || p.yaw.abs() > 360_000.
                    || !(0.001..=1000.).contains(&p.scale)
                {
                    return Err(error("move exceeds placement limits"));
                }
                Ok(())
            }
            "trail" => self.trail(id, w, sd),
            _ => self.scatter(id, w, sd),
        }
    }
    // Sample by arc length. In local coordinates +X is along the guide.
    fn trail(&mut self, id: &str, w: &mut Words<'_>, sd: u32) -> Result<()> {
        let n = w.length(MAX_INSTANCES)?;
        let [lo, hi] = interval(w.pop("scale").unwrap_or("1"), Unit::Metre)?;
        let [a, b] = interval(w.pop("yaw").unwrap_or("0"), Unit::Metre)?;
        let jitter = w.limited_len("jitter", 0., 0., 65536.)?;
        let snap = w.flag("snap")?;
        let spacing = w.limited_len("spacing", 0., 0., 65536.)?;
        let mut rng = Rng(w.pop("seed").map_or(Ok(seed(id, sd)), to_seed)?);
        let mut p = w.place()?;
        let mut guide = vec![];
        let mut length = 0.;
        while w.has() {
            let q = w.place()?;
            if (q - p).truncate().length() < 0.00001 {
                return Err(error("trail requires horizontal motion"));
            }
            let step = p.distance(q);
            guide.push((p, q, length, step));
            length += step;
            p = q;
        }
        if guide.is_empty() {
            return Err(error("trail needs two or more points"));
        }
        let reach = if self.rooted && id == "ThCanopy" {
            3.3
        } else {
            1.5
        };
        let mut k = 0;
        for i in 0..n {
            let u = if n == 1 {
                0.5
            } else {
                i as f64 / (n - 1) as f64
            };
            let t = length * u;
            while k + 1 < guide.len() && guide[k + 1].2 <= t {
                k += 1
            }
            let (p, q, start, step) = guide[k];
            let side = Vec3::Z.cross(q - p).normalize();
            let at = p.lerp(q, (t - start) / step) + side * rng.between(-jitter, jitter);
            let yaw = (q.y - p.y).atan2(q.x - p.x).to_degrees() + rng.between(a, b);
            let scale = rng.between(lo, hi);
            if self.water.wet(at.x, at.y, 0.4 * scale) || self.built(id, at, reach * scale) {
                continue;
            }
            self.put(Placement {
                id: id.to_owned(),
                at,
                yaw,
                scale,
                snap,
                spacing,
                variant: None,
                relation: None,
                line: 0,
            })?;
        }
        Ok(())
    }
    fn scatter(&mut self, id: &str, w: &mut Words<'_>, sd: u32) -> Result<()> {
        let unit = w.unit;
        let n = w.length(MAX_INSTANCES)?;
        if self.members.len() + n > MAX_INSTANCES {
            return Err(Diagnostic::limit("instances", MAX_INSTANCES));
        }
        let [a, b, c, d] = rect(w.next("a rectangle")?, w.unit)?;
        let [lo, hi] = interval(w.pop("scale").unwrap_or("1"), Unit::Metre)?;
        let [z0, z1] = interval(w.pop("z").unwrap_or("0"), unit)?;
        let [y0, y1] = interval(w.pop("yaw").unwrap_or("0,360"), Unit::Metre)?;
        let spacing = w.limited_len("spacing", 0., 0., 65536.)?;
        let snap = w.flag("snap")?;
        let avoid = w.pop("exclude").map(|s| rect(s, unit)).transpose()?;
        // Woods of about this size with open land between them.
        let groves = w.limited_len("groves", 0., 0., 2000.)?;
        let wanted = self.wanted(w)?;
        // A place on the land is a place on its surface.
        let snap = snap || wanted.is_some() || groves > 0.;
        let (on, sought) = (wanted.unwrap_or(super::land::On::Dry), wanted.is_some());
        // What the sea has left lies on the bare part of the beach.
        let margin = match (&self.land, on) {
            (Some(l), super::land::On::Strand) => -0.65 * l.land.shore[1],
            _ => 0.4 * lo,
        };
        let index = self.counts.entry(id.to_owned()).or_default();
        *index += 1;
        let mut rng = Rng(w
            .pop("seed")
            .map_or(Ok(seed(id, sd.wrapping_add(*index))), to_seed)?);
        self.spend(self.members.len())?;
        // Spacing is a shared rule for scatter groups, in world-space XY.
        // Bound both the number of attempts and the number of neighbours visited.
        let width = self
            .members
            .iter()
            .fold(spacing.max(0.01), |w, p| w.max(p.spacing));
        let cell = |p: Vec3| ((p.x / width).floor() as i64, (p.y / width).floor() as i64);
        let mut map: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (i, p) in self.members.iter().enumerate() {
            if p.spacing > 0. {
                map.entry(cell(p.at)).or_default().push(i);
            }
        }
        // Trunks may stand closer than the wide boulders of a landscape.
        let foot = hi * if id == "ThBoulder" { 1.2 } else { 0.4 };
        // Trees and boulders of a line that seeks its places make room for
        // each other. All other lines stand as they always did.
        let seeks = sought || groves > 0.;
        let body = Body::of(id, &self.bodies).filter(|_| seeks);
        let mut stand = match body {
            Some(_) => Stand::new(&self.members, &self.fences, &self.bodies),
            None => Stand::default(),
        };
        let mut lost = [0; WHY.len()];
        let mut accepted = 0;
        let most = 32 * n + 16;
        // A village may cover all the ground of a plant. A few then grow
        // beyond, because no model goes without a copy.
        let beyond = (self.land.as_ref().filter(|_| id.starts_with("Th"))).map(|l| {
            let [w, h] = l.land.size.map(|v| 0.4 * v);
            [a.min(-w), b.min(-h), c.max(w), d.max(h)]
        });
        'trial: for trial in 0..most + 512 {
            let [a, b, c, d] = match beyond {
                _ if trial < most => [a, b, c, d],
                Some(wide) if accepted < SOME.min(n) => wide,
                _ => break,
            };
            self.spend(1 + self.clear.len())?;
            let at = Vec3::new(rng.between(a, c), rng.between(b, d), rng.between(z0, z1));
            if self.clear.iter().any(|r| inside(*r, at)) || avoid.is_some_and(|r| inside(r, at)) {
                lost[0] += 1;
                continue;
            }
            if groves > 0. && !wooded([at.x, at.y], groves, sd, id, &mut rng) {
                lost[1] += 1;
                continue;
            }
            if self.water.wet(at.x, at.y, margin) {
                lost[2] += 1;
                continue;
            }
            // Every variant needs a copy, if need be in some other place.
            let any = sought && accepted < SOME.min(n) && trial > 24 * n;
            if !any && self.land.as_ref().is_some_and(|l| !l.suits(on, at.x, at.y)) {
                lost[3] += 1;
                continue;
            }
            // Trees with a crown keep more distance than grass.
            if self.built(id, at, foot.max(0.8 * spacing)) {
                lost[4] += 1;
                continue;
            }
            if self.fields.iter().any(|f| f.covers(at.x, at.y, foot)) {
                lost[4] += 1;
                continue;
            }
            for way in &self.ways {
                self.work += way.len() / 16;
                if way.covers(at.x, at.y, foot) {
                    lost[4] += 1;
                    continue 'trial;
                }
            }
            let (x, y) = cell(at);
            for u in x - 1..=x + 1 {
                for v in y - 1..=y + 1 {
                    if let Some(items) = map.get(&(u, v)) {
                        self.spend(items.len())?;
                        for &index in items {
                            let p = &self.members[index];
                            if (p.at.truncate() - at.truncate()).length_squared()
                                < spacing.max(p.spacing).powi(2)
                            {
                                lost[5] += 1;
                                continue 'trial;
                            }
                        }
                    }
                }
            }
            if let Some(body) = body {
                // The size it is going to have, drawn after the angle.
                let mut ahead = Rng(rng.0);
                ahead.unit();
                let body = body.scaled(ahead.between(lo, hi));
                let (near, looked) = stand.close([at.x, at.y], body);
                self.spend(looked)?;
                if near.is_some() {
                    lost[5] += 1;
                    continue;
                }
                stand.add([at.x, at.y], body);
            }
            if spacing > 0. {
                map.entry((x, y)).or_default().push(self.members.len());
            }
            self.put(Placement {
                id: id.to_owned(),
                at,
                yaw: rng.between(y0, y1),
                scale: rng.between(lo, hi),
                snap,
                spacing,
                variant: None,
                relation: None,
                line: 0,
            })?;
            accepted += 1;
            if accepted == n {
                return Ok(());
            }
        }
        // A landscape has as many shores and slopes as it has.
        let why = || {
            // The most frequent reasons first, without the rare ones.
            let tried: usize = lost.iter().sum();
            let mut list: Vec<_> = (WHY.iter().zip(lost))
                .map(|(why, k)| (100 * k / tried.max(1), *why))
                .filter(|(share, _)| *share >= 5)
                .collect();
            list.sort_by_key(|(share, _)| std::cmp::Reverse(*share));
            let list: Vec<_> = list.iter().map(|(k, why)| format!("{k}% {why}")).collect();
            format!("of all places tried {}", list.join(", "))
        };
        if seeks && accepted >= SOME.min(n) {
            // Nobody asked for the number of a plant of the catalog.
            if !id.starts_with("Th") {
                self.fewer
                    .push(json!({"name":id,"placed":{id:[accepted, n]},
                    "missing":[{"what":id,"where":format!("line {}", self.line),"why":why()}]}));
            }
            return Ok(());
        }
        // The plants of a landscape make room for a village or its waters.
        if id.starts_with("Th") {
            return Ok(());
        }
        Err(error(format!("insufficient clear space for {id}"))
            .detail("placed", accepted)
            .detail("wanted", n))
    }
    /// A boulder of the landscape rolls aside where a tree of another line
    /// stands in it.
    pub fn roll(&mut self) -> Result<()> {
        let stones = self.members.iter().enumerate();
        let stones: Vec<_> = stones.filter(|(_, p)| p.id == "ThBoulder").collect();
        let stones: Vec<_> = stones.into_iter().map(|(i, _)| i).collect();
        if stones.is_empty() {
            return Ok(());
        }
        self.spend(self.members.len())?;
        // Boulders do not disturb each other.
        let stand = Stand::new(&self.members, &[], &self.bodies);
        for i in stones {
            let Placement { at, scale, .. } = self.members[i];
            let Some(body) = Body::of("ThBoulder", &self.bodies) else {
                continue;
            };
            let body = body.scaled(scale);
            let (near, looked) = stand.close([at.x, at.y], body);
            self.spend(looked)?;
            let Some(([x, y], apart)) = near else {
                continue;
            };
            let from = (at.y - y).atan2(at.x - x).to_degrees();
            for k in 0..36 {
                // To both sides in turn, then a little further away.
                let turn = 30. * f64::from((k % 12 + 1) / 2) * if k % 2 == 0 { 1. } else { -1. };
                let far = apart + 0.05 + 0.5 * apart * f64::from(k / 12);
                let to = tidy(Vec3::new(x, y, at.z) + spin(from + turn, Vec3::new(far, 0., 0.)));
                let (near, looked) = stand.close([to.x, to.y], body);
                self.spend(looked + self.clear.len())?;
                let foot = 1.2 * scale;
                let free = near.is_none()
                    && !self.clear.iter().any(|r| inside(*r, to))
                    && !self.water.wet(to.x, to.y, foot)
                    && !self.plots.covers(to.x, to.y, foot)
                    && !self.fields.iter().any(|f| f.covers(to.x, to.y, foot))
                    && !self.ways.iter().any(|w| w.covers(to.x, to.y, foot));
                if free {
                    self.members[i].at = to;
                    break;
                }
            }
        }
        Ok(())
    }
    /// Per-name shuffle bags keep all variants in use and preserve the
    /// assignment when a camera, an unrelated model or a placement moves.
    pub fn assign(&mut self, families: &Names, sd: u32) {
        for p in &mut self.members[self.assigned..] {
            if let Some(family) = families.get(&p.id) {
                let (rng, bag, last) = self
                    .bags
                    .entry(p.id.clone())
                    .or_insert_with(|| (Rng(seed(&p.id, sd)), vec![], usize::MAX));
                if bag.is_empty() {
                    bag.extend(0..family.len());
                    for i in (1..bag.len()).rev() {
                        let k = (rng.unit() * (i + 1) as f64) as usize;
                        bag.swap(i, k);
                    }
                    if bag.last() == Some(last) {
                        let k = bag.len() - 1;
                        bag.swap(0, k);
                    }
                }
                *last = bag.pop().unwrap();
                p.variant = Some(family[*last].clone());
            }
        }
        self.assigned = self.members.len();
    }
    /// Every copy has its model, none is left to draw.
    pub fn settled(&mut self) {
        self.assigned = self.members.len();
    }
    /// All placements and the line of each.
    pub fn expand(
        mut self,
        names: &Names,
        families: &Names,
        sd: u32,
    ) -> Result<(Vec<Value>, Vec<usize>)> {
        self.assign(families, sd);
        let mut output = vec![];
        let mut lines = vec![];
        for p in self.members {
            let id = p.variant.as_ref().unwrap_or(&p.id);
            let aliases = names
                .get(id)
                .ok_or_else(|| error(format!("unknown model {}", p.id)))?;
            for id in aliases {
                if output.len() >= MAX_INSTANCES {
                    return Err(Diagnostic::limit("instances", MAX_INSTANCES));
                }
                let mut v = json!({"id":id,"at":point(p.at)});
                if p.yaw != 0. {
                    v["yaw"] = json!(p.yaw);
                }
                if p.scale != 1. {
                    v["scale"] = json!(p.scale);
                }
                if p.snap {
                    v["snap"] = json!(true);
                }
                output.push(v);
                lines.push(p.line);
            }
        }
        Ok((output, lines))
    }
}

/// Whether a plant of a wood stands here. All kinds share the woods of a seed,
/// and each has parts of them where it is common.
pub(in crate::script) fn wooded(
    [x, y]: [f64; 2],
    size: f64,
    sd: u32,
    id: &str,
    rng: &mut Rng,
) -> bool {
    let at = |k: f64, salt: u32| noise(k * x / size, k * y / size, sd ^ salt);
    let wood = smooth(
        -0.08,
        0.2,
        at(1., 0x5b) + 0.35 * at(2.7, 0x17) + 0.12 * at(8., 0x2f),
    );
    let own = seed(id, sd);
    let kind = 0.15 + 0.85 * smooth(-0.3, 0.3, at(0.8, own) + 0.4 * at(3.1, own ^ 0x35));
    // A few stand alone in the open.
    rng.unit() < (wood * kind).max(0.012)
}
