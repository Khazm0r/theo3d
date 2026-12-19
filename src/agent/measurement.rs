//! Evaluate a complete, portable scene. Screen-space constraints use the
//! real renderer, frontmost part IDs and fixed cameras. No image matching
//! shortcut may bypass geometric validity.
use super::{
    edit,
    job::{Goal, Job, View},
};
use crate::diagnostic::{Diagnostic, Result};
use crate::language::{Cache, Influence};
use crate::model::{Build, SetStats};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use theo_io::{ExportError, Format, Scene};
use theo_render::{CameraSpec, Image, Look, Pass};

#[derive(Debug, Clone, Copy)]
pub enum Metric {
    Size(usize),
    Center(usize),
    Min(usize),
    Max(usize),
    Gap(usize),
    Offset(usize),
    Triangles,
    Vertices,
    Parts,
    Genus,
    Area,
    Volume,
    Components,
    Cavities,
    Pixels,
    Coverage,
    Width,
    Height,
    Border,
}
impl Metric {
    pub fn parse(name: &str) -> Option<Self> {
        use Metric::*;
        if let Some((kind, a)) = name.split_once('.') {
            let i = match a {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => return None,
            };
            return Some(match kind {
                "size" => Size(i),
                "center" => Center(i),
                "min" => Min(i),
                "max" => Max(i),
                "gap" => Gap(i),
                "offset" => Offset(i),
                _ => return None,
            });
        }
        Some(match name {
            "triangles" => Triangles,
            "vertices" => Vertices,
            "parts" => Parts,
            "genus" => Genus,
            "area" => Area,
            "volume" => Volume,
            "components" => Components,
            "cavities" => Cavities,
            "pixels" => Pixels,
            "coverage" => Coverage,
            "width" => Width,
            "height" => Height,
            "border" => Border,
            _ => return None,
        })
    }
    pub fn pair(self) -> bool {
        matches!(self, Self::Gap(_) | Self::Offset(_))
    }
    pub fn image(self) -> bool {
        matches!(
            self,
            Self::Pixels | Self::Coverage | Self::Width | Self::Height | Self::Border
        )
    }
    pub fn region(self) -> bool {
        matches!(self, Self::Pixels | Self::Coverage)
    }
    pub fn whole(self) -> bool {
        matches!(self, Self::Parts | Self::Components | Self::Cavities)
    }
    pub fn length(self) -> bool {
        use Metric::*;
        matches!(
            self,
            Size(_) | Center(_) | Min(_) | Max(_) | Gap(_) | Offset(_)
        )
    }
}

pub(super) fn look(name: &str, v: &View) -> Result<Look> {
    let mut camera = CameraSpec::view(name)?;
    camera.height = Some(v.height.0);
    camera.target = Some(v.target.map(|n| n.0));
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let useful = (v.size[0] as usize * v.size[1] as usize).div_ceil(16384);
    let look = Look {
        size: v.size,
        camera,
        pass: Pass::Id,
        samples: 1,
        threads: Some(workers.min(useful).min(32)),
        ..Look::default()
    };
    Ok(look)
}
fn render(scene: &Scene, name: &str, v: &View) -> Result<Image> {
    Ok(theo_render::render(scene, &look(name, v)?)?)
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub values: Vec<f64>,
    pub regions: Vec<Option<[u32; 4]>>,
    pub fault: Option<Value>,
    pub suspects: Vec<usize>,
}
impl Reading {
    pub fn valid(&self) -> bool {
        self.fault.is_none()
    }
    pub fn solved(&self, job: &Job) -> bool {
        self.valid()
            && job
                .goals
                .iter()
                .zip(&self.values)
                .all(|(g, &x)| g.residual(x) == 0.)
    }
    pub fn summary(&self) -> Value {
        match &self.fault {
            Some(v) => json!({"error":v}),
            None => json!({"got":self.values}),
        }
    }
    pub fn open(&self, job: &Job) -> Value {
        let mut out = vec![];
        for (i, g) in job.goals.iter().enumerate() {
            let val = self.values.get(i).copied();
            if val.is_some_and(|x| g.residual(x) == 0.) {
                continue;
            }
            let mut row = g.description(i, val, &job.knobs);
            if g.metric.image() {
                row["visible_rect"] = json!(self.regions.get(i).copied().flatten());
            }
            out.push(row);
        }
        Value::Array(out)
    }
}

fn raster(query: &Goal, frame: &Image, part: Option<usize>) -> (f64, Option<[u32; 4]>) {
    let [width, height] = frame.size();
    let [x, y, w, h] = query.spec.rect.unwrap_or([0, 0, width, height]);
    let mut hits = 0;
    let mut edges = 0;
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for v in y..y + h {
        let offset = ((v * width + x) * 2) as usize;
        let row = &frame.pixels()[offset..offset + (2 * w) as usize];
        for (j, p) in row.chunks_exact(2).enumerate() {
            let id = u16::from_be_bytes([p[0], p[1]]) as usize;
            if id == 0 || part.is_some_and(|i| id != i + 1) {
                continue;
            }
            let u = x + j as u32;
            hits += 1;
            if u == 0 || v == 0 || u + 1 == width || v + 1 == height {
                edges += 1;
            }
            left = left.min(u);
            top = top.min(v);
            right = right.max(u + 1);
            bottom = bottom.max(v + 1);
        }
    }
    let rect = (hits > 0).then(|| [left, top, right - left, bottom - top]);
    let value = match query.metric {
        Metric::Pixels => hits as f64,
        Metric::Coverage => hits as f64 / (w * h) as f64,
        Metric::Border => edges as f64,
        Metric::Width => rect.map_or(0, |r| r[2]) as f64,
        Metric::Height => rect.map_or(0, |r| r[3]) as f64,
        _ => unreachable!("view contract"),
    };
    (value, rect)
}

fn read(
    g: &Goal,
    scene: &Scene,
    set: Option<SetStats>,
    images: &BTreeMap<&str, Image>,
) -> Result<(f64, Option<[u32; 4]>)> {
    use Metric::*;
    let all = scene.parts();
    let index = |id: &String| {
        all.iter()
            .position(|p| p.id == *id)
            .ok_or_else(|| Diagnostic::new("unknown_id", json!({"id":id}), "no such output part"))
    };
    let selected = g.spec.part.as_ref().map(index).transpose()?;
    if let Some(view) = &g.spec.view {
        return Ok(raster(g, &images[view.as_str()], selected));
    }
    let other = g
        .spec
        .other
        .as_ref()
        .map(index)
        .transpose()?
        .map(|i| all[i].solid.metrics().bounds);
    let m = selected.map(|i| all[i].solid.metrics());
    let bound = m.map_or_else(|| scene.bounds(), |m| m.bounds);
    let size = m.map_or_else(|| scene.size(), |m| m.size);
    let single = || {
        m.or_else(|| (all.len() == 1).then(|| all[0].solid.metrics()))
            .ok_or_else(|| Diagnostic::new("metric", json!({"need":"part"}), "select one shell"))
    };
    let csg = || {
        set.ok_or_else(|| {
            Diagnostic::new(
                "metric",
                json!({"need":"boolean"}),
                "requires a set operation",
            )
        })
    };
    let aggregate = set.filter(|_| m.is_none());
    let val = match g.metric {
        Size(i) => bound.max[i] - bound.min[i],
        Min(i) => bound.min[i],
        Max(i) => bound.max[i],
        Center(i) => (bound.min[i] + bound.max[i]) * 0.5,
        Gap(i) => other.unwrap().min[i] - bound.max[i],
        Offset(i) => {
            let r = other.unwrap();
            ((r.min[i] - bound.min[i]) + (r.max[i] - bound.max[i])) * 0.5
        }
        Triangles => size.triangles as f64,
        Vertices => size.vertices as f64,
        Parts => all.len() as f64,
        Genus => single()?.genus as f64,
        Area => match aggregate {
            Some(s) => s.area,
            None => single()?.area,
        },
        Volume => match aggregate {
            Some(s) => s.volume,
            None => single()?.volume,
        },
        Components => csg()?.components as f64,
        Cavities => (all.len() - csg()?.components) as f64,
        _ => unreachable!("validation requires a view"),
    };
    if !(val.is_finite() && val.abs() <= 1e100) {
        return Err(Diagnostic::new("metric", json!({}), "out of range"));
    }
    Ok((val, None))
}

pub struct Candidate {
    pub reading: Reading,
    pub scene: Option<Scene>,
    pub cache: Cache,
}
fn check(job: &Job, source: &str, prev: &Cache) -> Result<Candidate> {
    let (Build { scene, set, .. }, cache) =
        crate::build_with_limit(source, Some(job.max_tris), Some(prev))?;
    let scene = scene.ok_or(ExportError::EmptyResult)?;
    scene.check_output(Format::Glb)?;
    let mut images = BTreeMap::new();
    for (name, v) in &job.views {
        let image = render(&scene, name, v).map_err(|e| e.detail("view", name.as_str()))?;
        images.insert(name.as_str(), image);
    }
    let mut reading = Reading {
        values: vec![],
        regions: vec![],
        fault: None,
        suspects: vec![],
    };
    for (i, g) in job.goals.iter().enumerate() {
        let (value, rect) = read(g, &scene, set, &images).map_err(|e| e.detail("goal", i))?;
        reading.values.push(value);
        reading.regions.push(rect);
    }
    Ok(Candidate {
        scene: Some(scene),
        reading,
        cache: cache.unwrap_or_else(|| prev.cleared()),
    })
}

pub fn evaluate(job: &Job, p: &[u32], prev: &Cache) -> Candidate {
    let source = edit::apply(&job.source, &job.knobs, p);
    match check(job, &source, prev) {
        Ok(c) => c,
        Err(e) => {
            let fault = e.render(false);
            let mut suspects = vec![];
            if let (Some(a), Some(b)) = (fault["at"].as_u64(), fault["end"].as_u64()) {
                // Byte positions in a rejected trial belong to its own
                // spelling of the source, e.g. -2mm may now read 100mm.
                let updated;
                let flow = if source == job.source {
                    Some(&job.flow)
                } else {
                    updated =
                        Influence::parse(&source, job.knobs.iter().map(|k| k.name.as_str())).ok();
                    updated.as_ref()
                };
                if let Some(flow) = flow {
                    suspects.extend((0..job.knobs.len()).filter(|&j| {
                        flow.near(a as usize, b as usize, fault["field"].as_str(), j)
                    }));
                }
            }
            Candidate {
                scene: None,
                cache: prev.cleared(),
                reading: Reading {
                    values: vec![],
                    regions: vec![],
                    fault: Some(fault),
                    suspects,
                },
            }
        }
    }
}
