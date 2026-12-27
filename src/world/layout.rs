//! Resolve references, counts, scatter and terrain anchors before any model
//! is tessellated. No path in the job is ever opened.
use super::{Diagnostic, Prototype, Result, fail};
use crate::generate::{
    Make, Recipe,
    basin::Waters,
    hash,
    hills::Hill,
    land::Land,
    plots::Plots,
    relief::{Dip, Relief},
    terrain::Terrain,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// A furnished house takes about a thousand, a place has up to a hundred.
pub(crate) const MAX_INSTANCES: usize = 200_000;
// A building of twenty rooms in one style has about 250 models.
// A 256-part group can expand into several fragments. Keep the aggregate
// triangle, placement, memory, source and work budgets independent of this cap.
pub(crate) const MAX_PROTOTYPES: usize = 4096;
pub(super) const MAX_COLLIDERS: usize = 65_536;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Job {
    v: u32,
    pub seed: u32,
    pub chunk: f64,
    pub view: [f32; 3],
    pub far: f32,
    /// Place of the scene in a larger world, in metres.
    #[serde(default)]
    pub origin: Option<[f64; 2]>,
    #[serde(
        default,
        deserialize_with = "crate::document::value::objects::<_,_,MAX_PROTOTYPES>"
    )]
    pub prototypes: Vec<Prototype>,
    #[serde(
        default,
        deserialize_with = "crate::document::value::objects::<_,_,MAX_INSTANCES>"
    )]
    place: Vec<Place>,
    #[serde(
        default,
        deserialize_with = "crate::document::value::objects::<_,_,MAX_INSTANCES>"
    )]
    scatter: Vec<Scatter>,
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    ground: Option<Ground>,
    /// Lakes, rivers, sea and canals. The ground is lowered below them.
    #[serde(default)]
    pub water: Waters,
    /// Lights without a model.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_, _, MAX_GLOWS>"
    )]
    pub glow: Vec<super::lamps::Glow>,
}
/// Lights that a world names one by one.
const MAX_GLOWS: usize = 4096;
fn one() -> f32 {
    1.
}
fn unit() -> [f32; 2] {
    [1., 1.]
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    id: String,
    at: [f32; 3],
    #[serde(default)]
    yaw: f32,
    #[serde(default = "one")]
    scale: f32,
    #[serde(default)]
    snap: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scatter {
    id: String,
    count: usize,
    rect: [f32; 4],
    #[serde(default = "unit")]
    scale: [f32; 2],
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,32>"
    )]
    exclude: Vec<[f32; 4]>,
    #[serde(default)]
    spacing: f32,
    #[serde(default)]
    z: f32,
    #[serde(default)]
    snap: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ground {
    first: [i32; 2],
    grid: [usize; 2],
    cells: usize,
    size: f64,
    relief: f64,
    base: f64,
    #[serde(default)]
    plaza: f64,
    #[serde(default, deserialize_with = "crate::document::value::bounded::<_,_,7>")]
    lod: Vec<usize>,
    #[serde(default, deserialize_with = "crate::document::value::bounded::<_,_,7>")]
    distances: Vec<f64>,
    #[serde(default)]
    collision: bool,
    /// The same as in the job. Its hills go on across the border.
    #[serde(default)]
    origin: [f64; 2],
    #[serde(skip)]
    water: Waters,
    /// Soils, grass and paths. Without them the ground has one colour.
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    dress: Option<super::ground::Dress>,
    /// Hollows for water.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,64>"
    )]
    dips: Vec<Dip>,
    /// Hills that the script raised.
    #[serde(
        default,
        deserialize_with = "crate::document::value::bounded::<_,_,64>"
    )]
    hills: Vec<Hill>,
    /// A desert, swamp, coast or volcano.
    #[serde(default, deserialize_with = "crate::document::value::optional_object")]
    land: Option<Land>,
    /// Level places for buildings.
    #[serde(default)]
    plots: Plots,
    #[serde(skip)]
    shape: OnceLock<Arc<Relief>>,
}
impl Ground {
    fn tile(&self, seed: u32, tile: [i32; 2]) -> Terrain {
        let shape = self.shape.get_or_init(|| {
            let bare = self.bare(tile);
            Arc::new(Relief {
                beds: self
                    .dress
                    .iter()
                    .flat_map(|d| d.beds(&bare, seed))
                    .collect(),
                hills: self.hills.clone(),
                dips: self.dips.clone(),
                land: self.land.clone(),
            })
        });
        Terrain {
            shape: shape.clone(),
            ..self.bare(tile)
        }
    }
    /// The terrain before paths and hollows.
    fn bare(&self, tile: [i32; 2]) -> Terrain {
        Terrain {
            shape: Arc::new(Relief {
                hills: self.hills.clone(),
                land: self.land.clone(),
                ..Default::default()
            }),
            tile,
            cells: self.cells,
            size: self.size,
            relief: self.relief,
            base: self.base,
            plaza: self.plaza,
            origin: self.origin.map(|v| (v / self.step()).round() as i32),
            water: self.water.clone(),
            plots: self.plots.clone(),
        }
    }
    fn step(&self) -> f64 {
        self.size / self.cells as f64
    }
    fn check(&self) -> Result<usize> {
        let parts = self.origin.map(|v| v / self.step());
        if parts.iter().any(|v| (v - v.round()).abs() > 0.001) {
            let side = self.grid.map(|n| n as f64 * self.size);
            return Err(fail(
                "origin",
                "the cells of both grounds have to meet, use a multiple of step",
            )
            .detail("step", self.step())
            .detail("ground", side.to_vec()));
        }
        if self.grid.iter().any(|&v| !(1..=64).contains(&v)) {
            return Err(fail(
                "ground.grid",
                "expected positive grid dimensions up to 64",
            ));
        }
        Relief {
            hills: self.hills.clone(),
            dips: self.dips.clone(),
            ..Default::default()
        }
        .check()?;
        if let Some(d) = &self.dress {
            d.check()?;
        }
        self.bare(self.first).check()?;
        self.bare(std::array::from_fn(|i| {
            self.first[i] + self.grid[i] as i32 - 1
        }))
        .check()?;
        let n = self.grid[0] * self.grid[1];
        if n > MAX_PROTOTYPES {
            return Err(Diagnostic::limit("prototypes", MAX_PROTOTYPES));
        }
        let full = n * (2 * self.cells * self.cells + 12 * self.cells);
        let limit = crate::game::prototype::STORED;
        if full > limit {
            return Err(Diagnostic::limit("world_triangles", limit));
        }
        Ok(n)
    }
    fn height(&self, seed: u32, at: [f32; 3]) -> Result<f64> {
        let step = self.size / self.cells as f64;
        let mut cell = [0; 2];
        let mut frac = [0.; 2];
        for i in 0..2 {
            let lo = self.first[i] * self.cells as i32;
            let hi = lo + (self.grid[i] * self.cells) as i32;
            // Accept the exact rounded outermost edge of the exported mesh.
            if at[i] < (lo as f64 * step) as f32 || at[i] > (hi as f64 * step) as f32 {
                return Err(fail("snap", "placement outside ground"));
            }
            let p = (at[i] as f64 / step).clamp(lo as f64, hi as f64);
            cell[i] = (p.floor() as i32).min(hi - 1);
            frac[i] = p - cell[i] as f64;
        }
        let [x, y] = cell;
        let [u, v] = frac;
        let t = self.tile(seed, self.first);
        if !t.plain() {
            return Ok(t.mesh_height(seed, cell, frac));
        }
        let a = t.sample(seed, x, y);
        let c = t.sample(seed, x + 1, y + 1);
        // Same diagonal as the two top triangles. Not bilinear interpolation.
        Ok(if u >= v {
            a * (1. - u) + t.sample(seed, x + 1, y) * (u - v) + c * v
        } else {
            a * (1. - v) + t.sample(seed, x, y + 1) * (v - u) + c * u
        })
    }
}
/// Standing water of a swamp: its level, the corner and size of the ground, and
/// the depth in rows of growing Y.
pub(super) struct Marsh {
    pub level: f64,
    pub frame: [[f64; 2]; 2],
    pub side: [usize; 2],
    pub depth: Vec<f64>,
    /// The water without cellars, in convex pieces. Empty without a cellar.
    pub pieces: Vec<Vec<[f64; 2]>>,
}
impl Job {
    /// Ground at a place, None without one or beyond its edge.
    pub fn floor(&self, x: f64, y: f64) -> Option<f64> {
        let g = self.ground.as_ref()?;
        g.height(self.seed, [x as f32, y as f32, 0.]).ok()
    }
    /// Where buildings stand in the ground.
    pub fn plots(&self) -> &[crate::generate::plots::Plot] {
        self.ground.as_ref().map_or(&[], |g| g.plots.list())
    }
    pub fn marsh(&self) -> Result<Option<Marsh>> {
        let ground = self.ground.as_ref();
        let Some((g, level)) = ground.and_then(|g| Some((g, g.land.as_ref()?.level()?))) else {
            return Ok(None);
        };
        let lo = g.first.map(|i| f64::from(i) * g.size);
        let size = g.grid.map(|n| n as f64 * g.size);
        let side = size.map(|v| ((0.5 * v) as usize).clamp(32, 256));
        // Every pixel that touches a cellar is dry.
        let gap = 0.5 * libm::hypot(size[0] / side[0] as f64, size[1] / side[1] as f64);
        let [a, b] = [lo, [lo[0] + size[0], lo[1] + size[1]]];
        let mut pieces = vec![vec![a, [b[0], a[1]], b, [a[0], b[1]]]];
        for pit in g.plots.pits() {
            pieces = pit.pierce(pieces);
        }
        if pieces.len() == 1 {
            pieces.clear();
        }
        let mut depth = Vec::with_capacity(side[0] * side[1]);
        for j in 0..side[1] {
            for i in 0..side[0] {
                let at = |k: usize, i: usize| {
                    (lo[k] + size[k] * (i as f64 + 0.5) / side[k] as f64) as f32
                };
                let p = [at(0, i), at(1, j), 0.];
                let dry = g.plots.dug(f64::from(p[0]), f64::from(p[1]), gap);
                depth.push(if dry {
                    0.
                } else {
                    level - g.height(self.seed, p)?
                });
            }
        }
        Ok(Some(Marsh {
            level,
            frame: [lo, size],
            side,
            depth,
            pieces,
        }))
    }
}
/// Terrain height below a position, exactly as `snap` adds it.
pub(crate) fn height(
    ground: &serde_json::Value,
    water: &Waters,
    seed: u32,
    at: [f32; 3],
) -> Result<f64> {
    Ok(heights(ground, water, seed, &[at])?[0])
}
/// The same for many positions.
pub(crate) fn heights(
    ground: &serde_json::Value,
    water: &Waters,
    seed: u32,
    list: &[[f32; 3]],
) -> Result<Vec<f64>> {
    Heights::new(ground, water, seed)?.at(list)
}
/// A finished ground that is asked more than once.
pub(crate) struct Heights(Ground, u32);
impl Heights {
    pub fn new(ground: &serde_json::Value, water: &Waters, seed: u32) -> Result<Self> {
        let mut ground: Ground = crate::generate::parse_job(&ground.to_string())?;
        ground.water = water.clone();
        ground.check()?;
        Ok(Self(ground, seed))
    }
    pub fn at(&self, list: &[[f32; 3]]) -> Result<Vec<f64>> {
        // One after the other builds the ground, the rest shares it.
        let first = list.first().map(|&at| self.0.height(self.1, at));
        first.transpose()?;
        let rows = list.chunks(512);
        let some = |_, row: &[[f32; 3]]| -> Result<Vec<f64>> {
            row.iter().map(|&at| self.0.height(self.1, at)).collect()
        };
        let all = theo_geom::try_parts(rows, 8 * list.len(), |r| r.len(), some)?;
        Ok(all.concat())
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Instance {
    pub model: usize,
    pub at: [f32; 3],
    pub yaw: f32,
    pub scale: f32,
}
fn rect(r: &[f32; 4]) -> bool {
    r.iter().all(|v| v.abs() <= 1_000_000.) && r[0] < r[2] && r[1] < r[3]
}
fn valid_size(s: f32) -> bool {
    (0.001..=1000.).contains(&s)
}
fn check_proto(p: &Prototype) -> Result<()> {
    if usize::from(p.recipe.is_some())
        + usize::from(p.program.is_some())
        + usize::from(p.model.is_some())
        != 1
    {
        return Err(fail(
            "prototypes",
            "choose exactly one inline recipe, model or program",
        ));
    }
    if p.id.is_empty()
        || p.id.len() > 64
        || !p
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(fail(
            "id",
            "expected 1..64 ASCII letters, digits, underscore or hyphen",
        ));
    }
    if p.lod.len() > 7 {
        return Err(Diagnostic::limit("levels", 8));
    }
    if p.colliders > 256 {
        return Err(Diagnostic::limit("colliders", 256));
    }
    if p.bake_normals.is_some() && p.atlas.is_none() {
        return Err(fail("bake_normals", "requires an atlas"));
    }
    if p.atlas.is_some() && p.texture_size.is_some() {
        return Err(fail("texture_size", "cannot combine with atlas"));
    }
    Ok(())
}
pub(super) struct Plan {
    pub instances: Vec<Instance>,
    pub counts: Vec<usize>,
}
impl Job {
    /// The dressed ground, if there is one, and its number of tiles.
    pub fn dressed(&self) -> Option<super::ground::Site<'_>> {
        let g = self.ground.as_ref()?;
        Some(super::ground::Site {
            dress: g.dress.as_ref()?,
            terrain: g.tile(self.seed, g.first),
            grid: g.grid,
            seed: self.seed,
            shift: g.origin,
            mix: self.mix(),
        })
    }
    /// Another order of random things for each place in a larger world.
    fn mix(&self) -> u32 {
        let [x, y] = self.origin.unwrap_or_default().map(|v| v as i64 as u32);
        if [x, y] == [0; 2] {
            return 0;
        }
        hash(x ^ hash(y ^ 0x51ed))
    }
    fn add(&self, list: &mut Vec<Instance>, mut inst: Instance, snap: bool) -> Result<()> {
        if !valid_size(inst.scale)
            || !inst.at.iter().all(|n| n.abs() <= 1_000_000.)
            || inst.yaw.abs() > 360_000.
        {
            return Err(fail(
                "transform",
                "invalid position, degrees or uniform scale",
            ));
        }
        if snap {
            let grid = self
                .ground
                .as_ref()
                .ok_or_else(|| fail("snap", "ground required"))?;
            inst.at[2] += grid.height(self.seed, inst.at)? as f32;
        }
        inst.yaw = inst.yaw.rem_euclid(360.);
        list.push(inst);
        Ok(())
    }
    pub fn plan(&mut self) -> Result<Plan> {
        if self.v != 1 {
            return Err(Diagnostic::new(
                "version",
                serde_json::json!({"need":1}),
                "expected world version 1",
            ));
        }
        if !(0.25..=65536.).contains(&self.chunk)
            || !(0.01..=4_000_000.).contains(&self.far)
            || self.view.iter().any(|c| c.abs() > 1_000_000.)
        {
            return Err(fail("view", "invalid chunk size, camera or far distance"));
        }
        if let Some(ground) = &mut self.ground {
            ground.water = self.water.clone();
        }
        let tiles = self
            .ground
            .as_ref()
            .map(Ground::check)
            .transpose()?
            .unwrap_or(0);
        if self.prototypes.len() + tiles > MAX_PROTOTYPES {
            return Err(Diagnostic::limit("prototypes", MAX_PROTOTYPES));
        }
        let mut names = BTreeMap::new();
        for (i, p) in self.prototypes.iter().enumerate() {
            check_proto(p).map_err(|e| e.detail("prototype", i))?;
            if names.insert(p.id.as_str(), i).is_some() {
                return Err(fail("id", "duplicate prototype").detail("id", p.id.clone()));
            }
        }
        let lookup = |id: &str| {
            names.get(id).copied().ok_or_else(|| {
                fail("id", "unknown prototype")
                    .detail("id", id.chars().take(64).collect::<String>())
            })
        };
        let mut n = self.place.len() + tiles;
        let mut counts = vec![0usize; names.len()];
        for p in &self.place {
            counts[lookup(&p.id)?] += 1;
        }
        for s in &self.scatter {
            let id = lookup(&s.id)?;
            n = n.saturating_add(s.count);
            counts[id] = counts[id].saturating_add(s.count);
            if s.count == 0
                || !rect(&s.rect)
                || s.exclude.len() > 32
                || !s.exclude.iter().all(rect)
                || !s.scale.iter().copied().all(valid_size)
                || s.scale[0] > s.scale[1]
                || !(s.spacing == 0. || (0.01..=65536.).contains(&s.spacing))
            {
                return Err(fail(
                    "scatter",
                    "invalid rectangle, count, spacing, scale or exclusion list",
                ));
            }
        }
        if n > MAX_INSTANCES {
            return Err(Diagnostic::limit("instances", MAX_INSTANCES));
        }
        if n == 0 {
            return Err(fail("instances", "expected at least one placement"));
        }
        let mut shapes = if self.ground.as_ref().is_some_and(|g| g.collision) {
            tiles
        } else {
            0
        };
        for (p, &cnt) in self.prototypes.iter().zip(&counts) {
            if cnt == 0 {
                return Err(fail("prototypes", "unused prototype").detail("id", p.id.clone()));
            }
            shapes += cnt * (p.colliders + p.boxes.len());
        }
        if shapes > MAX_COLLIDERS {
            return Err(Diagnostic::limit("colliders", MAX_COLLIDERS));
        }
        let mut instances = Vec::with_capacity(n);
        // Thousands of trees ask for the height of the ground below them.
        let some = |_, places: &[Place]| {
            let mut list = Vec::with_capacity(places.len());
            for p in places {
                let at = Instance {
                    model: lookup(&p.id)?,
                    at: p.at,
                    yaw: p.yaw,
                    scale: p.scale,
                };
                self.add(&mut list, at, p.snap)?;
            }
            Ok::<_, Diagnostic>(list)
        };
        let work = 8 * self.place.len();
        for list in theo_geom::try_parts(self.place.chunks(512), work, |p| p.len(), some)? {
            instances.extend(list);
        }
        for (i, s) in self.scatter.iter().enumerate() {
            let model = lookup(&s.id)?;
            let mut rng = hash(self.seed ^ self.mix() ^ (i as u32).wrapping_mul(0x87d9_1783));
            let mut rand = |a: f32, b: f32| {
                rng = rng.wrapping_add(0x9e37_79b9);
                (a as f64 + (b as f64 - a as f64) * (hash(rng) as f64 / 4_294_967_296.)) as f32
            };
            let mut filled: BTreeMap<(i32, i32), Vec<[f32; 2]>> = BTreeMap::new();
            let mut accepted = 0;
            let [x0, y0, x1, y1] = s.rect;
            for _ in 0..s.count * 32 + 16 {
                let x = rand(x0, x1);
                let y = rand(y0, y1);
                if s.exclude
                    .iter()
                    .any(|r| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3])
                {
                    continue;
                }
                if s.spacing > 0. {
                    let a = (x as f64 / s.spacing as f64).floor() as i32;
                    let b = (y as f64 / s.spacing as f64).floor() as i32;
                    let busy = (a - 1..=a + 1).any(|p| {
                        (b - 1..=b + 1).any(|q| {
                            filled.get(&(p, q)).is_some_and(|cells| {
                                cells.iter().any(|&[u, v]| {
                                    (x as f64 - u as f64).powi(2) + (y as f64 - v as f64).powi(2)
                                        < (s.spacing as f64).powi(2)
                                })
                            })
                        })
                    });
                    if busy {
                        continue;
                    }
                    filled.entry((a, b)).or_default().push([x, y]);
                }
                self.add(
                    &mut instances,
                    Instance {
                        model,
                        at: [x, y, s.z],
                        yaw: rand(0., 360.),
                        scale: rand(s.scale[0], s.scale[1]),
                    },
                    s.snap,
                )?;
                accepted += 1;
                if accepted == s.count {
                    break;
                }
            }
            if accepted < s.count {
                return Err(
                    fail("spacing", "insufficient free space within attempt budget")
                        .detail("scatter", i)
                        .detail("placed", accepted),
                );
            }
        }
        if let Some(g) = &self.ground {
            for y in 0..g.grid[1] {
                for x in 0..g.grid[0] {
                    let tile = [g.first[0] + x as i32, g.first[1] + y as i32];
                    let model = self.prototypes.len();
                    let recipe = Recipe {
                        v: 1,
                        seed: self.seed,
                        make: Make::Terrain(g.tile(self.seed, tile)),
                    };
                    self.prototypes.push(Prototype {
                        id: format!("@{}:{}", tile[0], tile[1]),
                        recipe: Some(recipe),
                        lod: g.lod.clone(),
                        distances: g.distances.clone(),
                        colliders: usize::from(g.collision),
                        ..Default::default()
                    });
                    counts.push(1);
                    instances.push(Instance {
                        model,
                        at: [0.; 3],
                        yaw: 0.,
                        scale: 1.,
                    });
                }
            }
        }
        Ok(Plan { instances, counts })
    }
}
