//! Source generators emit regular, independently editable v1 documents.
//! The existing parser and topology checks remain the authority for them.
mod building;
mod craft;
pub(crate) mod downs;
pub(crate) use craft::hash;
pub(crate) mod basin;
mod flora;
pub(crate) mod hills;
pub(crate) mod land;
pub(crate) mod net;
pub(crate) mod paving;
pub(crate) mod plants;
pub(crate) mod plots;
pub(crate) mod relief;
mod solid;
pub(crate) mod terrain;
pub(crate) mod turf;

use super::{Diagnostic, Result, read_limited, stage::Stage};
use crate::game::collision::HeightField;
use craft::Craft;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use theo_io::{Format, Scene};
use theo_render::Look;

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Version 1 generator recipe. Pass - to read stdin.
    job: PathBuf,
    /// New directory for the ordinary model, look, recipe and metadata.
    /// Without -o, print the validated model on stdout.
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Render a studio view with the generated materials.
    #[arg(long, requires = "out")]
    preview: bool,
    /// Render device. By default short pictures use the cpu, long ones auto.
    #[arg(long, requires = "preview", value_parser = ["cpu", "gpu", "auto"])]
    device: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recipe {
    pub v: u32,
    pub seed: u32,
    pub make: Make,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pine {
    height: f64,
    tiers: usize,
    #[serde(default)]
    snow: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Oak {
    height: f64,
    branches: usize,
    #[serde(default)]
    autumn: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grass {
    height: f64,
    blades: usize,
    #[serde(default)]
    flowers: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rock {
    size: f64,
    #[serde(default)]
    moss: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Make {
    Pine(#[serde(deserialize_with = "crate::document::value::named")] Pine),
    Oak(#[serde(deserialize_with = "crate::document::value::named")] Oak),
    Grass(#[serde(deserialize_with = "crate::document::value::named")] Grass),
    Rock(#[serde(deserialize_with = "crate::document::value::named")] Rock),
    Terrain(#[serde(deserialize_with = "crate::document::value::named")] terrain::Terrain),
    Building(#[serde(deserialize_with = "crate::document::value::named")] building::Building),
    Plant(#[serde(deserialize_with = "crate::document::value::named")] plants::Plant),
    Furrows(#[serde(deserialize_with = "crate::document::value::named")] plants::soil::Furrows),
}

/// A simpler form that a recipe draws itself for the distance.
pub(crate) struct Far {
    pub distance: f64,
    pub scene: Scene,
    pub look: Look,
}

pub(crate) struct Generated {
    pub document: String,
    pub look: String,
    pub meta: Value,
    pub border: Vec<String>,
    pub terrain_cells: Option<usize>,
    /// Heights to stand on where water covers the terrain.
    pub floor: Option<Vec<f64>>,
    /// The finished collision of a ground with buildings.
    pub field: Option<HeightField>,
    /// Radius and height of the only part of a plant to walk into.
    pub trunk: Option<[f64; 2]>,
    recipe: String,
}

pub(crate) fn invalid(field: &str, why: &str) -> Diagnostic {
    Diagnostic::new("recipe", json!({"field":field}), why)
}
pub(super) fn range(field: &str, n: f64, lo: f64, hi: f64) -> Result<()> {
    if !(lo..=hi).contains(&n) {
        return Err(invalid(field, &format!("expected {lo}..{hi}"))
            .detail("min", lo)
            .detail("max", hi));
    }
    Ok(())
}

pub(crate) fn read_job<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    let s = if p == Path::new("-") {
        read_limited(std::io::stdin().lock())?
    } else {
        read_limited(File::open(p)?)?
    };
    parse_job(&s)
}

pub(crate) fn parse_job<T: serde::de::DeserializeOwned>(s: &str) -> Result<T> {
    let mut de = serde_json::Deserializer::from_str(s);
    let fail = |path: &str, e: &serde_json::Error| {
        Diagnostic::new(
            "json",
            json!({"path":path,"line":e.line(),"col":e.column()}),
            e.to_string().chars().take(350).collect::<String>(),
        )
    };
    let crate::document::value::Object(job) = serde_path_to_error::deserialize(&mut de)
        .map_err(|e| fail(&e.path().to_string(), e.inner()))?;
    de.end().map_err(|e| fail(".", &e))?;
    Ok(job)
}
impl Recipe {
    /// A plant or soil of a field at one of its three levels.
    fn grow(&self, level: usize) -> Option<Result<plants::Grown>> {
        match &self.make {
            Make::Plant(p) => Some(p.grow(self.seed, level)),
            Make::Furrows(f) => Some(f.grow(self.seed, level)),
            _ => None,
        }
    }
    fn distances(&self) -> Option<Vec<f64>> {
        match &self.make {
            Make::Plant(p) => Some(p.distances()),
            Make::Furrows(f) => Some(f.distances().to_vec()),
            _ => None,
        }
    }
    /// Whether grass grows below this part: leaves, and stems of plants
    /// without a trunk.
    pub fn airy(&self, part: &str) -> bool {
        let Make::Plant(plant) = &self.make else {
            return false;
        };
        let firm = plants::species(&plant.kind).is_some_and(|s| s.crown > 0.);
        part.contains("Leaf") || part.contains("Petal") || !firm && part.contains("Bark")
    }
    /// Metres from which on the first own form for the distance is drawn.
    pub fn near(&self) -> Option<f64> {
        self.distances().map(|d| d[0])
    }
    /// The forms for the distance, if the recipe has its own.
    pub fn far(&self) -> Result<Vec<Far>> {
        let mut list = vec![];
        for (i, distance) in self.distances().into_iter().flatten().enumerate() {
            let Some(grown) = self.grow(i + 1).transpose()? else {
                break;
            };
            let scene = crate::build_with_limit(&grown.document, None, None)?
                .0
                .scene;
            list.push(Far {
                distance,
                scene: scene.ok_or(theo_io::ExportError::EmptyResult)?,
                look: Look::parse(&grown.look.to_string())?,
            });
        }
        Ok(list)
    }
    /// Materials with patterns that a scene of a game shows. Those that move
    /// in the wind are called `Sway...`. Other recipes have plain colours.
    pub fn finish(&self) -> Option<Look> {
        Look::parse(&self.grow(0)?.ok()?.look.to_string()).ok()
    }
    pub fn from_path(p: &Path) -> Result<Generated> {
        read_job::<Self>(p)?.generate()
    }
    pub fn generate(&self) -> Result<Generated> {
        if self.v != 1 {
            return Err(Diagnostic::new(
                "version",
                json!({"need":1}),
                "expected generator version 1",
            ));
        }
        if let Some(grown) = self.grow(0).transpose()? {
            return self.grown(grown);
        }
        let near = if let Make::Terrain(t) = &self.make {
            t.check()?;
            Some(t.near())
        } else {
            None
        };
        let mut craft = Craft::new(self.seed);
        let mut border = vec![];
        let mut field = None;
        let (kind, info) = match self.make {
            Make::Pine(Pine {
                height,
                tiers,
                snow,
            }) => ("pine", flora::pine(&mut craft, height, tiers, snow)?),
            Make::Oak(Oak {
                height,
                branches,
                autumn,
            }) => ("oak", flora::oak(&mut craft, height, branches, autumn)?),
            Make::Grass(Grass {
                height,
                blades,
                flowers,
            }) => ("grass", flora::grass(&mut craft, height, blades, flowers)?),
            Make::Rock(Rock { size, moss }) => ("rock", flora::rock(&mut craft, size, moss)?),
            Make::Terrain(ref t) => {
                let t = near.as_ref().unwrap_or(t);
                // Both ask for all heights, below a village for a million.
                let info = std::thread::scope(|scope| {
                    let made = scope.spawn(|| t.field(self.seed));
                    let info = t.build(&mut craft, self.seed);
                    field = made.join().expect("the heights of a ground");
                    info
                })?;
                border.extend(craft.ids());
                ("terrain", info)
            }
            Make::Building(ref b) => ("building", b.build(&mut craft)?),
            Make::Plant(_) | Make::Furrows(_) => unreachable!("grown above"),
        };
        let (doc, look) = craft.finish(self.seed);
        let document = doc.to_string();
        if document.len() > crate::MAX_BYTES {
            return Err(Diagnostic::limit("bytes", crate::MAX_BYTES));
        }
        let meta = json!({"v":1,"kind":kind,"seed":self.seed,"model":"model.json","look":"look.json","xy_border":border,"features":info});
        Ok(Generated {
            document,
            look: serde_json::to_string_pretty(&look).unwrap(),
            meta,
            border,
            terrain_cells: if let Make::Terrain(t) = &self.make {
                Some(t.cells)
            } else {
                None
            },
            floor: if let Some(t) = &near {
                t.floor(self.seed)
            } else {
                None
            },
            field,
            trunk: None,
            recipe: serde_json::to_string_pretty(self).unwrap(),
        })
    }
    fn grown(&self, grown: plants::Grown) -> Result<Generated> {
        if grown.document.len() > crate::MAX_BYTES {
            return Err(Diagnostic::limit("bytes", crate::MAX_BYTES));
        }
        let (kind, info) = match &self.make {
            Make::Plant(p) => ("plant", p.info(grown.trunk)),
            _ => ("furrows", json!({})),
        };
        let meta = json!({"v":1,"kind":kind,"seed":self.seed,"model":"model.json",
            "look":"look.json","xy_border":[],"features":info});
        Ok(Generated {
            document: grown.document,
            look: serde_json::to_string_pretty(&grown.look).unwrap(),
            meta,
            border: vec![],
            terrain_cells: None,
            floor: None,
            field: None,
            trunk: grown.trunk,
            recipe: serde_json::to_string_pretty(self).unwrap(),
        })
    }
}
impl Generated {
    pub fn opening(&self) -> Option<[f64; 2]> {
        let gap = &self.meta["features"]["opening"];
        Some([gap["width"].as_f64()?, gap["height"].as_f64()?])
    }
    pub fn scene(&self) -> Result<Scene> {
        crate::build_with_limit(&self.document, None, None)?
            .0
            .scene
            .ok_or_else(|| theo_io::ExportError::EmptyResult.into())
    }
    pub fn save(&self, dir: &Path, scene: &Scene) -> Result<Value> {
        fs::write(dir.join("model.json"), &self.document)?;
        fs::write(dir.join("look.json"), &self.look)?;
        fs::write(dir.join("recipe.json"), &self.recipe)?;
        let mut meta = self.meta.clone();
        let b = scene.bounds();
        meta["parts"] = json!(scene.parts().len());
        meta["triangles"] = json!(scene.size().triangles);
        meta["bounds"] = json!([b.min.to_array(), b.max.to_array()]);
        fs::write(
            dir.join("generated.json"),
            serde_json::to_vec_pretty(&meta).unwrap(),
        )?;
        Ok(meta)
    }
}
pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let stage = args.out.as_deref().map(Stage::new).transpose()?;
    let result = Recipe::from_path(&args.job)?;
    let scene = result.scene()?;
    scene.check_output(Format::Glb)?;
    let mut look = Look::parse(&result.look)?;
    crate::device(&mut look, args.device.as_deref(), Some(&result.look))?;
    if let Some(stage) = stage {
        let mut report = result.save(stage.dir(), &scene)?;
        if args.preview {
            let image = theo_render::render(&scene, &look)?;
            image.write_png(File::create(stage.dir().join("preview.png"))?)?;
            if look.device != theo_render::Device::Cpu {
                report["renderer"] = image.renderer().clone();
                fs::write(
                    stage.dir().join("generated.json"),
                    serde_json::to_vec_pretty(&report).unwrap(),
                )?;
            }
        }
        stage.finish()?;
        Ok((report, 0))
    } else {
        Ok((serde_json::from_str(&result.document).unwrap(), 0))
    }
}
