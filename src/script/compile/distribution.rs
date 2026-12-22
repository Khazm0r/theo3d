use super::{
    BTreeMap, Diagnostic, Result, Rng, Unit, Value, Vec3, Words, error, json, point, seed, to_seed,
};
type Names = BTreeMap<String, Vec<String>>;

pub(super) struct Placement {
    id: String,
    at: Vec3,
    yaw: f64,
    scale: f64,
    snap: bool,
    spacing: f64,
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
        })
    }
}
#[derive(Default)]
pub(super) struct Layout {
    members: Vec<Placement>,
    clear: Vec<[f64; 4]>,
    work: usize,
    counts: BTreeMap<String, u32>,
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
impl Layout {
    fn spend(&mut self, n: usize) -> Result<()> {
        self.work += n;
        if self.work > 25_000_000 {
            return Err(Diagnostic::limit("placement_work", 25_000_000));
        }
        Ok(())
    }
    pub fn put(&mut self, p: Placement) -> Result<()> {
        if self.members.len() >= 50000 {
            return Err(Diagnostic::limit("instances", 50000));
        }
        if p.at.abs().max_element() > 1_000_000.
            || p.yaw.abs() > 360_000.
            || !(0.001..=1000.).contains(&p.scale)
        {
            return Err(error("placement, rotation or scale out of bounds"));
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
            "put" => self.put(Placement::new(id, w.place()?, w)?),
            "row" => {
                let n = w.length(50000)?;
                let start = w.place()?;
                let by = w.place()?;
                let rot = w.opt("turn", 0.)?;
                let p = Placement::new(id, start, w)?;
                for i in 0..n {
                    self.put(Placement {
                        id: p.id.clone(),
                        at: start + by * (i as f64),
                        yaw: p.yaw + rot * (i as f64),
                        ..p
                    })?;
                }
                Ok(())
            }
            "move" => {
                let n = w.length(50000)?;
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
        let n = w.length(50000)?;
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
            self.put(Placement {
                id: id.to_owned(),
                at,
                yaw,
                scale: rng.between(lo, hi),
                snap,
                spacing,
            })?;
        }
        Ok(())
    }
    fn scatter(&mut self, id: &str, w: &mut Words<'_>, sd: u32) -> Result<()> {
        let unit = w.unit;
        let n = w.length(50000)?;
        if self.members.len() + n > 50000 {
            return Err(Diagnostic::limit("instances", 50000));
        }
        let [a, b, c, d] = rect(w.next("a rectangle")?, w.unit)?;
        let [lo, hi] = interval(w.pop("scale").unwrap_or("1"), Unit::Metre)?;
        let [z0, z1] = interval(w.pop("z").unwrap_or("0"), unit)?;
        let [y0, y1] = interval(w.pop("yaw").unwrap_or("0,360"), Unit::Metre)?;
        let spacing = w.limited_len("spacing", 0., 0., 65536.)?;
        let snap = w.flag("snap")?;
        let avoid = w.pop("exclude").map(|s| rect(s, unit)).transpose()?;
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
        let mut accepted = 0;
        'trial: for _ in 0..(32 * n + 16) {
            self.spend(1 + self.clear.len())?;
            let at = Vec3::new(rng.between(a, c), rng.between(b, d), rng.between(z0, z1));
            if self.clear.iter().any(|r| inside(*r, at)) || avoid.is_some_and(|r| inside(r, at)) {
                continue;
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
                                continue 'trial;
                            }
                        }
                    }
                }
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
            })?;
            accepted += 1;
            if accepted == n {
                return Ok(());
            }
        }
        Err(error(format!("insufficient clear space for {id}"))
            .detail("placed", accepted)
            .detail("wanted", n))
    }
    pub fn expand(self, names: &Names, families: &Names, sd: u32) -> Result<Vec<Value>> {
        // Per-name shuffle bags keep all variants in use and preserve the
        // assignment when a camera, an unrelated model or a placement moves.
        let mut bags = BTreeMap::<&str, (Rng, Vec<usize>, usize)>::new();
        let mut output = vec![];
        for p in self.members {
            let id = if let Some((key, family)) = families.get_key_value(&p.id) {
                let (rng, bag, last) = bags
                    .entry(key)
                    .or_insert_with(|| (Rng(seed(key, sd)), vec![], usize::MAX));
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
                &family[*last]
            } else {
                &p.id
            };
            let aliases = names
                .get(id)
                .ok_or_else(|| error(format!("unknown model {}", p.id)))?;
            for id in aliases {
                if output.len() >= 50000 {
                    return Err(Diagnostic::limit("instances", 50000));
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
            }
        }
        Ok(output)
    }
}
