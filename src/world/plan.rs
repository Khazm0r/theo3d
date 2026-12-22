//! Compare a scene with the size its author planned. Rays measure the free
//! space between walls, floor and ceiling, so a room that is too small shows
//! up before anybody spends time on its details. The result is advice.
use super::*;
use theo_render::{Look, Probe};
mod draw;

/// Sizes in metres, reported in the unit of the script.
pub(crate) struct Plan {
    pub line: usize,
    pub unit: f64,
    pub inside: bool,
    /// Width, depth and height. An area may leave its height open (0).
    pub size: Vec3,
    /// Centre of the floor.
    pub at: Vec3,
    pub yaw: f64,
    pub eye: Option<f64>,
    pub layers: Option<[f64; 2]>,
    pub gauges: Vec<Gauge>,
}
pub(crate) struct Gauge {
    pub line: usize,
    pub model: String,
    /// Allowed width, depth and height of one of `count` stacked units.
    pub limits: [Option<[f64; 2]>; 3],
    pub count: usize,
}

const LOW: f64 = 0.75;
const HIGH: f64 = 1.33;
/// Height of the figure in the pictures, in metres.
pub(super) const PERSON: f64 = 1.8;
const LAYERS: [&str; 3] = ["front", "middle", "back"];
const SIDES: [&str; 4] = ["left", "right", "near", "far"];
/// Rows and columns of an area to look at.
const CELLS: usize = 32;

/// The floor plan as seen by the camera.
struct Frame {
    /// Floor centre.
    at: Vec3,
    /// To the right and into the picture, along the sides of the plan.
    right: Vec3,
    ahead: Vec3,
    /// Along `right` and `ahead`, then the height.
    half: [f64; 2],
    height: f64,
    /// The planned depth runs across the picture.
    turned: bool,
}
impl Frame {
    fn new(plan: &Plan, sight: Vec3) -> Self {
        let (s, c) = libm::sincos(plan.yaw.to_radians());
        let axes = [Vec3::new(c, s, 0.), Vec3::new(-s, c, 0.)];
        // A camera looking straight down has no far side of its own.
        let turned = sight.dot(axes[0]).abs() > 1.001 * sight.dot(axes[1]).abs();
        let axis = axes[usize::from(!turned)];
        let ahead = if sight.dot(axis) < 0. { -axis } else { axis };
        let [w, d] = [plan.size.x, plan.size.y].map(|x| 0.5 * x);
        Self {
            at: plan.at,
            right: Vec3::new(ahead.y, -ahead.x, 0.),
            ahead,
            half: if turned { [d, w] } else { [w, d] },
            height: plan.size.z,
            turned,
        }
    }
    fn point(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.at + self.right * x + self.ahead * y + Vec3::Z * z
    }
    fn local(&self, p: Vec3) -> [f64; 2] {
        let d = p - self.at;
        [d.dot(self.right), d.dot(self.ahead)]
    }
    /// Across and along the picture as width and depth of the plan line.
    fn sides<T>(&self, [across, along]: [T; 2]) -> [T; 2] {
        if self.turned {
            [along, across]
        } else {
            [across, along]
        }
    }
}

struct Person {
    at: Vec3,
    /// Along the sight line, as in `layers`.
    distance: f64,
}

pub(super) struct Survey<'a> {
    plan: &'a Plan,
    frame: Frame,
    probe: Probe,
    eye: Vec3,
    /// Horizontal sight line. None for a view straight down.
    sight: Option<Vec3>,
    /// Whether an object id belongs to a terrain tile.
    terrain: Vec<bool>,
    bounds: Bounds,
    /// Lowest and highest position of what exists, along the frame.
    built: [Option<[f64; 2]>; 2],
    people: Vec<Person>,
    pub report: Value,
}

/// Terrain without collision carries no height field, so ask its recipe.
fn is_ground(job: &Job, model: usize) -> bool {
    let recipe = job.prototypes[model].recipe.as_ref();
    recipe.is_some_and(|r| matches!(r.make, crate::generate::Make::Terrain(_)))
}

/// The value three quarters of the way up. A few rays end at a column or
/// leave through a door, neither of them decides the size of the room.
fn typical(mut hits: Vec<f64>, least: usize) -> Option<f64> {
    if hits.len() < least.max(1) {
        return None;
    }
    hits.sort_by(f64::total_cmp);
    Some(hits[(hits.len() - 1) * 3 / 4])
}

/// Shortest run of cells with nine tenths of the content, as first..end.
fn crowded(rows: &[usize]) -> Option<[usize; 2]> {
    let total: usize = rows.iter().sum();
    let mut best: Option<[usize; 2]> = None;
    for a in 0..rows.len() {
        let mut sum = 0;
        for (b, n) in rows.iter().enumerate().skip(a) {
            sum += n;
            if total > 0 && sum * 10 >= total * 9 {
                if best.is_none_or(|[c, d]| b + 1 - a < d - c) {
                    best = Some([a, b + 1]);
                }
                break;
            }
        }
    }
    best
}

impl<'a> Survey<'a> {
    pub fn new(
        plan: &'a Plan,
        job: &Job,
        scene: &Built,
        batches: &[Batch],
        bounds: Bounds,
        look: &Look,
    ) -> Result<Self> {
        let groups: Vec<_> = batches
            .iter()
            .map(|b| LayoutGroup {
                name: String::new(),
                nodes: b.layout(&scene.models, job, 0),
            })
            .collect();
        let probe = scene.catalog.library.probe(&groups, bounds)?;
        let camera = probe.camera(look)?;
        let flat = Vec3::new(-camera.back.x, -camera.back.y, 0.);
        let sight = (flat.length() > 0.05).then(|| flat.normalize());
        let mut terrain = vec![false];
        for b in batches {
            let ground = is_ground(job, b.model);
            terrain.resize(terrain.len() + b.items.len(), ground);
        }
        let mut survey = Self {
            plan,
            frame: Frame::new(plan, sight.unwrap_or_default()),
            probe,
            eye: camera.position(),
            sight,
            terrain,
            bounds,
            built: [None; 2],
            people: vec![],
            report: json!({}),
        };
        let mut issues = vec![];
        let mut report = json!({"line":plan.line,"kind":if plan.inside {"room"} else {"area"}});
        if plan.unit != 1. {
            report["unit"] = json!("cm");
        }
        let [w, d, h] = plan.size.to_array().map(|x| survey.show(x));
        report["planned"] = if plan.size.z > 0. {
            json!([w, d, h])
        } else {
            json!([w, d])
        };
        if plan.inside {
            survey.room(&mut report, &mut issues);
        } else {
            survey.area(job, scene, batches, &mut report, &mut issues)?;
        }
        survey.eye_height(&mut report, &mut issues);
        survey.layers(&camera, look, &mut report, &mut issues);
        for g in &plan.gauges {
            survey.gauge(g, job, scene, batches, &mut issues)?;
        }
        survey.people = survey.people(&camera);
        report["issues"] = json!(issues);
        survey.report = report;
        Ok(survey)
    }
    pub fn differs(&self) -> bool {
        self.report["issues"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    }

    /// Two decimals of a metre in the unit of the script.
    fn show(&self, x: f64) -> f64 {
        let digits = 100. * self.plan.unit;
        (x / self.plan.unit * digits).round() / digits + 0.
    }
    fn is_terrain(&self, id: u16) -> bool {
        self.terrain.get(id as usize) == Some(&true)
    }
    fn compare(&self, why: &str, planned: f64, built: f64, issues: &mut Vec<Value>) {
        let ratio = built / planned;
        if !(LOW..=HIGH).contains(&ratio) {
            issues.push(json!({"why":why,"line":self.plan.line,
                "planned":self.show(planned),"built":self.show(built)}));
        }
    }

    /// Floor below a position. Terrain wins over the things on it.
    fn floor(&self, x: f64, y: f64) -> Option<f64> {
        let mut p = self.frame.point(x, y, 0.);
        if self.terrain.contains(&true) {
            p.z = self.bounds.max.z + 1.;
            for _ in 0..64 {
                let hit = self.probe.cast(p, -Vec3::Z)?;
                p.z -= hit.distance;
                if self.is_terrain(hit.object_id) {
                    return Some(p.z);
                }
                p.z -= 1e-4 * (1. + hit.distance);
            }
            return None;
        }
        let headroom = if self.frame.height > 0. {
            0.5 * self.frame.height
        } else {
            f64::INFINITY
        };
        p.z += headroom.min(2.2);
        let hit = self.probe.cast(p, -Vec3::Z)?;
        (hit.normal.z > 0.).then_some(p.z - hit.distance)
    }

    /// Not inside a solid, with some room around.
    fn free(&self, p: Vec3, radius: f64) -> bool {
        (0..8).all(|i| {
            let (s, c) = libm::sincos(i as f64 * std::f64::consts::FRAC_PI_4 + 0.1);
            let dir = Vec3::new(c, s, 0.);
            self.probe
                .cast(p, dir)
                .is_none_or(|h| h.distance > radius && h.normal.dot(dir) < 0.)
        })
    }

    fn room(&mut self, report: &mut Value, issues: &mut Vec<Value>) {
        let f = &self.frame;
        // Something may stand in the middle. Take the closest free place.
        let mut start = None;
        let mut places: Vec<_> = (-3..=3)
            .flat_map(|i| (-3..=3).map(move |j| [f64::from(i) / 12., f64::from(j) / 12.]))
            .collect();
        places.sort_by(|a, b| (a[0].hypot(a[1])).total_cmp(&b[0].hypot(b[1])));
        'search: for z in [1.5f64, 0.8, 0.3].map(|z| z.min(0.5 * f.height)) {
            for [x, y] in &places {
                let p = f.point(x * 2. * f.half[0], y * 2. * f.half[1], z);
                if self.free(p, 0.02 * f.half[0].min(f.half[1]).min(10.)) {
                    start = Some(p);
                    break 'search;
                }
            }
        }
        let Some(start) = start else {
            issues.push(json!({"why":"no_room","line":self.plan.line}));
            return;
        };
        let cast = |p: Vec3, dir: Vec3| self.probe.cast(p, dir).map(|h| h.distance);
        // Step aside only as far as nothing is in the way.
        let beside = |p: Vec3, dir: Vec3, reach: f64, steps: &'static [f64]| {
            steps.iter().filter_map(move |k| {
                let step: f64 = k * reach;
                let q = p + dir * step;
                (step == 0. || cast(p, dir * step.signum()).is_none_or(|d| d > step.abs() + 0.05))
                    .then_some(q)
            })
        };
        const FEW: &[f64] = &[-0.4, -0.2, 0., 0.2, 0.4];
        // Uneven steps do not fall into the rhythm of a row of windows.
        const MANY: &[f64] = &[
            -0.43, -0.37, -0.29, -0.2, -0.13, -0.04, 0., 0.06, 0.14, 0.22, 0.31, 0.4,
        ];
        let spread: Vec<_> = beside(start, f.right, f.half[0], FEW)
            .flat_map(|p| beside(p, f.ahead, f.half[1], FEW).collect::<Vec<_>>())
            .collect();
        let along = |dir: Vec3, from: &[Vec3]| {
            let hits: Vec<_> = from.iter().filter_map(|p| cast(*p, dir)).collect();
            // A row of tall windows leaves about half of a wall.
            typical(hits, from.len().div_ceil(3))
        };
        let floor = along(-Vec3::Z, &spread).map_or(f.at.z, |d| start.z - d);
        let roof = along(Vec3::Z, &spread).map(|d| start.z + d);
        let tall = roof.map_or(f.height, |z| z - floor);
        let mut open = vec![];
        let mut reach = [None; 4];
        for (i, dir) in [-f.right, f.right, -f.ahead, f.ahead]
            .into_iter()
            .enumerate()
        {
            let (side, half) = if i < 2 {
                (f.ahead, f.half[1])
            } else {
                (f.right, f.half[0])
            };
            let mut from = vec![];
            for z in [0.25, 0.5, 0.8] {
                let mut p = start;
                p.z = floor + z * tall;
                from.extend(beside(p, side, half, MANY));
            }
            // Measure from the centre of the plan, not from the free place.
            let [x, y] = f.local(start);
            let shift = [-x, x, -y, y][i];
            reach[i] = along(dir, &from).map(|d| d + shift);
            if reach[i].is_none() {
                open.push(SIDES[i]);
            }
        }
        if roof.is_none() {
            open.push("top");
        }
        // Many pictures leave out the wall behind the camera. There the room
        // ends with its floor, at most at the edge of the plan.
        if reach[2].is_none() {
            let [x, y] = f.local(start);
            let steps = (0..=64).map(|i| y - (y + f.half[1]) * f64::from(i) / 64.);
            let edge = steps
                .take_while(|y| {
                    let below = self.floor(x, *y);
                    below.is_some_and(|z| (z - floor).abs() < 0.25 * tall)
                })
                .last();
            reach[2] = Some(-edge.unwrap_or(y));
        }
        let axis = |k: usize| Some([-reach[2 * k]?, reach[2 * k + 1]?]);
        let built = [axis(0), axis(1)];
        let sizes = f.sides(built.map(|b| b.map(|[a, b]| b - a)));
        let goal = self.plan.size;
        for (why, planned, size) in [("width", goal.x, sizes[0]), ("depth", goal.y, sizes[1])] {
            if let Some(size) = size {
                self.compare(why, planned, size, issues);
            }
        }
        if roof.is_some() {
            self.compare("height", goal.z, tall, issues);
        }
        let missing: Vec<_> = open.iter().filter(|s| **s != "near").collect();
        if !missing.is_empty() {
            issues.push(json!({"why":"open","line":self.plan.line,"sides":missing}));
        }
        let [w, d] = sizes.map(|s| s.map(|s| self.show(s)));
        report["built"] = json!([w, d, roof.map(|_| self.show(tall))]);
        if !open.is_empty() {
            report["open"] = json!(open);
        }
        self.built = built;
    }

    fn area(
        &mut self,
        job: &Job,
        scene: &Built,
        batches: &[Batch],
        report: &mut Value,
        issues: &mut Vec<Value>,
    ) -> Result<()> {
        let f = &self.frame;
        let cell = f.half.map(|h| 2. * h / CELLS as f64);
        let top = self.bounds.max.z + 1.;
        let mut ground = [[0; CELLS]; 2];
        for i in 0..CELLS {
            for j in 0..CELLS {
                let [x, y] = [(i, 0), (j, 1)].map(|(n, k)| (n as f64 + 0.5) * cell[k] - f.half[k]);
                let mut p = f.point(x, y, 0.);
                p.z = top;
                if self.probe.cast(p, -Vec3::Z).is_some() {
                    ground[0][i] += 1;
                    ground[1][j] += 1;
                }
            }
        }
        let mut filled = vec![[false; CELLS]; CELLS];
        let mut highest = f64::NEG_INFINITY;
        for batch in batches {
            let model = &scene.models[batch.model];
            if is_ground(job, batch.model) {
                continue;
            }
            for item in &batch.items {
                let b = item.bounds(model.bounds)?;
                // Paving and other flat parts do not fill a space.
                if b.max.z < f.at.z + 0.5 {
                    continue;
                }
                let corners = [
                    [b.min.x, b.min.y],
                    [b.max.x, b.min.y],
                    [b.min.x, b.max.y],
                    [b.max.x, b.max.y],
                ]
                .map(|[x, y]| f.local(Vec3::new(x, y, 0.)));
                let span: [[f64; 2]; 2] = std::array::from_fn(|k| {
                    let v = corners.map(|c| (c[k] + f.half[k]) / cell[k]);
                    [
                        v.into_iter().fold(f64::INFINITY, f64::min),
                        v.into_iter().fold(f64::NEG_INFINITY, f64::max),
                    ]
                });
                if span.iter().any(|[a, b]| *b <= 0. || *a >= CELLS as f64) {
                    continue;
                }
                highest = highest.max(b.max.z);
                let [xs, ys] =
                    span.map(|[a, b]| a.max(0.) as usize..(b.ceil() as usize).min(CELLS));
                for column in &mut filled[xs] {
                    column[ys.clone()].fill(true);
                }
            }
        }
        let goal = f.sides([2. * f.half[0], 2. * f.half[1]]);
        let ground = f.sides(ground).map(|rows| {
            let used = |n: &usize| *n * 4 >= CELLS;
            let first = rows.iter().position(used);
            first.map_or(0, |a| rows.iter().rposition(used).unwrap() + 1 - a)
        });
        let ground: [f64; 2] = std::array::from_fn(|k| ground[k] as f64 / CELLS as f64 * goal[k]);
        self.compare("width", goal[0], ground[0], issues);
        self.compare("depth", goal[1], ground[1], issues);
        let rows = [
            std::array::from_fn::<_, CELLS, _>(|i| filled[i].iter().filter(|c| **c).count()),
            std::array::from_fn::<_, CELLS, _>(|j| filled.iter().filter(|c| c[j]).count()),
        ];
        let runs = rows.map(|r| crowded(&r));
        let built: [Option<[f64; 2]>; 2] =
            std::array::from_fn(|k| runs[k].map(|r| r.map(|n| n as f64 * cell[k] - f.half[k])));
        let content = f.sides(built.map(|b| b.map_or(0., |[a, b]| b - a)));
        for (k, axis) in ["width", "depth"].into_iter().enumerate() {
            if content[k] < 0.6 * goal[k] {
                issues.push(json!({"why":"crowded","line":self.plan.line,"axis":axis,
                    "planned":self.show(goal[k]),"built":self.show(content[k])}));
            }
        }
        let tall = (highest - f.at.z).max(0.);
        if f.height > 0. {
            self.compare("height", f.height, tall, issues);
        }
        let [gx, gy, cx, cy, tall] =
            [ground[0], ground[1], content[0], content[1], tall].map(|x| self.show(x));
        report["built"] = json!([gx, gy, tall]);
        report["content"] = json!([cx, cy]);
        self.built = built;
        Ok(())
    }

    fn eye_height(&self, report: &mut Value, issues: &mut Vec<Value>) {
        let mut p = self.eye;
        let mut floor = None;
        // Look through a railing or a branch below the camera to the ground.
        for _ in 0..16 {
            let Some(hit) = self.probe.cast(p, -Vec3::Z) else {
                break;
            };
            p.z -= hit.distance;
            floor = Some(p.z);
            if self.is_terrain(hit.object_id) || !self.terrain.contains(&true) {
                break;
            }
            p.z -= 1e-4 * (1. + hit.distance);
        }
        let height = self.eye.z - floor.unwrap_or(self.frame.at.z);
        report["eye"] = json!(self.show(height));
        if let Some(planned) = self.plan.eye {
            self.compare("eye", planned, height, issues);
        }
    }

    /// Depth of the plan in front of the camera, along the sight line.
    fn reach(&self, sight: Vec3) -> [f64; 2] {
        let f = &self.frame;
        let depth = |x: f64, y: f64| (f.point(x, y, 0.) - self.eye).dot(sight);
        let [a, b] = f.half;
        let all = [depth(-a, -b), depth(a, -b), depth(-a, b), depth(a, b)];
        let near = all.into_iter().fold(f64::INFINITY, f64::min).max(0.);
        [near, all.into_iter().fold(near, f64::max)]
    }
    fn borders(&self, [near, far]: [f64; 2]) -> [f64; 2] {
        let span = far - near;
        let usual = [near + 0.25 * span, near + 0.6 * span];
        self.plan.layers.unwrap_or(usual)
    }

    fn layers(
        &self,
        camera: &theo_render::Camera,
        look: &Look,
        report: &mut Value,
        issues: &mut Vec<Value>,
    ) {
        let Some(sight) = self.sight else {
            return;
        };
        let reach = self.reach(sight);
        if reach[1] <= 0. {
            issues.push(json!({"why":"behind_camera","line":self.plan.line}));
            return;
        }
        let borders = self.borders(reach);
        let [w, h] = look.size.map(f64::from);
        let across = 96usize;
        let down = ((across as f64 * h / w) as usize).clamp(1, 200);
        let mut seen = [0usize; 3];
        for y in 0..down {
            for x in 0..across {
                let (from, dir) = camera.sight(
                    (x as f64 + 0.5) / across as f64,
                    (y as f64 + 0.5) / down as f64,
                );
                let Some(hit) = self.probe.cast(from, dir) else {
                    continue;
                };
                // Bare ground reaches the horizon of every empty scene.
                if self.is_terrain(hit.object_id) {
                    continue;
                }
                let depth = (from + dir * hit.distance - self.eye).dot(sight);
                seen[borders.iter().filter(|b| depth > **b).count()] += 1;
            }
        }
        let share = seen.map(|n| (n as f64 * 1000. / (across * down) as f64).round() / 10.);
        report["layers"] = json!({"front":share[0],"middle":share[1],"back":share[2],
            "from":borders.map(|b| self.show(b))});
        // Only an author who names the layers promises all three.
        let first = if self.plan.layers.is_some() { 0 } else { 2 };
        for k in first..3 {
            if share[k] < 1. {
                issues.push(json!({"why":"empty","line":self.plan.line,"layer":LAYERS[k]}));
            }
        }
    }

    fn gauge(
        &self,
        g: &Gauge,
        job: &Job,
        scene: &Built,
        batches: &[Batch],
        issues: &mut Vec<Value>,
    ) -> Result<()> {
        // Join the pieces of a large model, but keep its variants apart.
        let mut sizes = BTreeMap::<&str, (Bounds, [f64; 2])>::new();
        for batch in batches {
            let id = job.prototypes[batch.model].id.as_str();
            let Some(rest) = id.strip_prefix(g.model.as_str()) else {
                continue;
            };
            let variant = match rest.rsplit_once("__") {
                _ if rest.is_empty() => "",
                Some((head, n)) if n.bytes().all(|b| b.is_ascii_digit()) => head,
                Some(_) => rest,
                None => continue,
            };
            let bounds = scene.models[batch.model].bounds;
            let scales = batch.items.iter().map(|i| f64::from(i.scale));
            let entry = sizes
                .entry(variant)
                .or_insert((bounds, [f64::INFINITY, 0.]));
            entry.0 = entry.0.union(bounds);
            for s in scales {
                entry.1 = [entry.1[0].min(s), entry.1[1].max(s)];
            }
        }
        if sizes.is_empty() {
            return Err(fail("gauge", "expected a placed model name")
                .detail("model", g.model.as_str())
                .detail("line", g.line));
        }
        for (k, axis) in ["width", "depth", "height"].into_iter().enumerate() {
            let Some([lo, hi]) = g.limits[k] else {
                continue;
            };
            let mut range = [f64::INFINITY, 0f64];
            for (b, [small, large]) in sizes.values() {
                let size = (b.max[k] - b.min[k]) / if k == 2 { g.count as f64 } else { 1. };
                range = [range[0].min(size * small), range[1].max(size * large)];
            }
            if range[0] < lo * 0.999 || range[1] > hi * 1.001 {
                issues.push(
                    json!({"why":"gauge","line":g.line,"model":g.model,"axis":axis,
                    "planned":[self.show(lo),self.show(hi)],"built":range.map(|x| self.show(x))}),
                );
            }
        }
        Ok(())
    }

    /// One person for each layer, where the camera can see all of them.
    fn people(&self, camera: &theo_render::Camera) -> Vec<Person> {
        let Some(sight) = self.sight else {
            return vec![];
        };
        let side = Vec3::new(sight.y, -sight.x, 0.);
        let [near, far] = self.reach(sight);
        let [a, b] = self.borders([near, far]);
        let mut found = vec![];
        // Alternate the sides, so nobody hides the next one.
        for ([lo, hi], turn) in [([near, a], 1.), ([a, b], -1.), ([b, far.max(b)], 1.)] {
            let place = [0.5, 0.7, 0.3, 0.9, 0.1].into_iter().find_map(|t| {
                let distance = lo + t * (hi - lo);
                // Sideways in parts of the visible width at this distance.
                let half = camera.fov_radians.map_or_else(
                    || 0.5 * camera.height().unwrap_or(0.),
                    |fov| distance * (0.5 * fov).tan(),
                ) * camera.aspect;
                [0.3, -0.3, 0.12, -0.12, 0.5, -0.5, 0.72, -0.72, 0.]
                    .into_iter()
                    .find_map(|x| {
                        let p = self.eye + sight * distance + side * (x * half * turn);
                        let [x, y] = self.frame.local(p);
                        if x.abs() > self.frame.half[0] || y.abs() > self.frame.half[1] {
                            return None;
                        }
                        let mut at = self.frame.point(x, y, 0.);
                        at.z = self.floor(x, y)?;
                        self.stands(camera, at).then_some(Person { at, distance })
                    })
            });
            found.extend(place);
        }
        found
    }
    fn stands(&self, camera: &theo_render::Camera, at: Vec3) -> bool {
        self.free(at + Vec3::Z * 1., 0.35)
            && self
                .probe
                .cast(at + Vec3::Z * 0.05, Vec3::Z)
                .is_none_or(|h| h.distance > PERSON)
            && [0.1, 0.9, 1.7].into_iter().all(|z| {
                let p = at + Vec3::Z * z;
                let inside = camera
                    .project(p)
                    .is_some_and(|(uv, _)| uv.iter().all(|x| (0.03..=0.97).contains(x)));
                let line = p - self.eye;
                inside
                    && self
                        .probe
                        .cast(self.eye, line)
                        .is_none_or(|h| h.distance > line.length() - 0.05)
            })
    }
}
