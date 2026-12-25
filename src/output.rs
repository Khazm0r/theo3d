//! One publication path for model, raster and stream requests. A scene is
//! never replaced on disk until all requested work, including encoding, succeeds.
use crate::diagnostic::{Diagnostic, Result};
use crate::{Cli, read_limited};
use serde_json::{Value, json};
use std::fs::File;

use std::path::{Path, PathBuf};
use theo_io::{Format, Scene};
use theo_render::{CameraSpec, Error, Image, Look, MaterialSpec, Pass};

#[derive(Debug, Default, PartialEq, clap::Args)]
pub struct Visual {
    /// Lossless GLB geometry compression. Requires EXT_meshopt_compression support.
    #[arg(long)]
    pub(crate) meshopt: bool,
    /// Camera, materials and lighting JSON. Explicit flags override settings, paint adds groups.
    #[arg(long)]
    pub(crate) look: Option<PathBuf>,
    /// Include the default visual settings in a glTF/GLB without specifying a look.
    #[arg(long)]
    styled: bool,
    /// Square edge N or width x height, e.g. 960x640.
    #[arg(long)]
    size: Option<String>,
    /// Camera: iso, front, back, left, right, top or bottom. PNG also accepts VIEW:PASS:SIZE:SAMPLES.
    #[arg(short = 'v', long)]
    view: Option<String>,
    /// Orthographic height in metres.
    #[arg(long, conflicts_with = "fov")]
    height: Option<f64>,
    /// Perspective vertical field of view in degrees.
    #[arg(long)]
    fov: Option<f64>,
    /// PNG channels: beauty, normal, mask, depth, albedo or id.
    #[arg(long)]
    pass: Option<String>,
    /// Primary samples per pixel (1..512). ID always uses one centre ray.
    #[arg(long)]
    samples: Option<u32>,
    /// PNG backend. By default short pictures use the cpu, long ones auto. cpu is deterministic.
    #[arg(long, value_parser = ["cpu", "gpu", "auto"])]
    device: Option<String>,
    /// CPU render and reconstruction threads (1..64, default automatic up to 32).
    #[arg(long)]
    threads: Option<usize>,
    /// Reproducible sampling seed.
    #[arg(long)]
    seed: Option<u32>,
    /// Assign `[part,...=]RRGGBB[,metal[,roughness]]` or a preset, repeatable.
    #[arg(short = 'p', long)]
    paint: Vec<String>,
    /// Secondary scattering events (1..6). Zero selects fast studio preview.
    #[arg(long)]
    bounces: Option<u32>,
    /// Hide the backdrop and ground from the camera, keep coverage as alpha.
    #[arg(long)]
    transparent: bool,
    /// Smooth sample noise within surfaces. Only affects lit PNGs.
    #[arg(long)]
    denoise: bool,
    /// Adjust the lit image in stops.
    #[arg(long, allow_negative_numbers = true)]
    exposure: Option<f64>,
}

fn dimensions(s: &str) -> Result<[u32; 2]> {
    let (a, b) = s.split_once(['x', 'X']).unwrap_or((s, s));
    let side = |v: &str| {
        v.parse::<u32>()
            .map_err(|_| Error::invalid("size", "expected N or WIDTHxHEIGHT"))
    };
    Ok([side(a)?, side(b)?])
}

impl Visual {
    fn camera(&self, look: &mut Look) -> Result<()> {
        if let Some(view) = &self.view {
            let mut fields = view.split(':');
            look.camera = CameraSpec::view(fields.next().unwrap_or_default())?;
            if let Some(pass) = fields.next() {
                if self.pass.is_some() {
                    return Err(Error::invalid("pass", "pass specified twice").into());
                }
                look.pass = pass.parse()?;
            }
            if let Some(size) = fields.next() {
                if self.size.is_some() {
                    return Err(Error::invalid("size", "size specified twice").into());
                }
                look.size = dimensions(size)?;
            }
            if let Some(samples) = fields.next() {
                if self.samples.is_some() {
                    return Err(Error::invalid("samples", "samples specified twice").into());
                }
                look.samples = samples
                    .parse()
                    .map_err(|_| Error::invalid("samples", "expected a positive sample count"))?;
            }
            if fields.next().is_some() {
                return Err(Error::invalid("view", "expected VIEW[:PASS[:SIZE[:SAMPLES]]]").into());
            }
        }
        if let Some(height) = self.height {
            look.camera.height = Some(height);
            look.camera.fov = None;
            look.camera.margin = None;
        }
        if let Some(fov) = self.fov {
            look.camera.fov = Some(fov);
            look.camera.height = None;
            if look.camera.eye.is_some() {
                look.camera.margin = None;
            }
        }
        Ok(())
    }

    fn settings(&self) -> Result<Look> {
        let text = self
            .look
            .as_ref()
            .map(|file| read_limited(File::open(file)?))
            .transpose()?;
        let mut look = text
            .as_deref()
            .map(Look::parse)
            .transpose()?
            .unwrap_or_default();
        if let Some(size) = &self.size {
            look.size = dimensions(size)?;
        }
        self.camera(&mut look)?;
        if let Some(pass) = &self.pass {
            look.pass = pass.parse::<Pass>()?;
        }
        if let Some(samples) = self.samples {
            look.samples = samples;
        }
        if let Some(threads) = self.threads {
            look.threads = Some(threads);
        }
        if let Some(seed) = self.seed {
            look.seed = seed;
        }
        for text in &self.paint {
            look.materials.push(MaterialSpec::paint(text)?);
        }
        if let Some(b) = self.bounces {
            look.bounces = b;
        }
        if self.transparent {
            look.transparent = true;
        }
        if self.denoise {
            look.denoise = true;
        }
        if let Some(e) = self.exposure {
            look.exposure = e;
        }
        crate::device(&mut look, self.device.as_deref(), text.as_deref())?;
        Ok(look)
    }
}

enum Mode {
    Model(Format),
    Png {
        look: Box<Look>,
        report_device: bool,
    },
    Styled(Format, Box<Look>),
}

pub struct Target<'a> {
    path: &'a Path,
    mode: Mode,
    meshopt: bool,
}

fn image_stats(image: &Image, look: &Look, report_device: bool) -> Value {
    let c = image.camera();
    let [width, height] = image.size();
    let mut camera = json!({
        "eye":c.position().to_array(),"right":c.right.to_array(),
        "up":c.up.to_array(),"back":c.back.to_array(),
        "near":c.near, "far":c.far,
    });
    if let Some(radians) = c.fov_radians {
        camera["fov"] = json!(radians.to_degrees());
        if let Some(lens) = &look.camera.lens {
            camera["lens"] = json!({"radius":lens.radius,"focus":lens.focus,"active":image.pass()==Pass::Beauty});
        }
    } else {
        camera["height"] = json!(c.height())
    }
    let mut stats = json!({"width":width,"height":height,"pass":image.pass().name(),"samples":image.samples(),
           "threads":image.workers(),"camera":camera,"seed":look.seed});
    // Keep legacy CPU session replies byte-stable, including token counts.
    if report_device || look.device != theo_render::Device::Cpu {
        stats["renderer"] = image.renderer().clone();
    }
    if image.pass() == Pass::Beauty {
        stats["bounces"] = json!(look.bounces);
        stats["denoise"] = json!(look.denoise && image.samples() > 1);
        stats["transparent"] = json!(look.transparent);
        stats["exposure"] = json!(look.exposure);
    }
    stats
}

pub fn prepare(cli: &Cli) -> Result<Option<Target<'_>>> {
    prepare_for(cli.out.as_deref(), cli.file.as_deref(), &cli.visual)
}

pub fn prepare_for<'a>(
    path: Option<&'a Path>,
    source: Option<&Path>,
    v: &Visual,
) -> Result<Option<Target<'a>>> {
    let visual = v
        != &Visual {
            meshopt: v.meshopt,
            ..Default::default()
        };
    if v.meshopt
        && !path
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
    {
        return Err(Diagnostic::new(
            "format",
            json!({"need":"glb"}),
            "--meshopt requires .glb output",
        ));
    }
    let Some(path) = path else {
        return if visual {
            Err(Diagnostic::new(
                "output",
                json!({"need":"-o FILE.png|glb|gltf"}),
                "visual options require an output path",
            ))
        } else {
            Ok(None)
        };
    };
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let png = ext.eq_ignore_ascii_case("png");
    let format = Format::from_extension(ext);
    if !png && format.is_none() {
        return Err(Diagnostic::new(
            "format",
            json!({"need":"glb gltf obj stl png"}),
            "unknown output extension",
        ));
    }
    for input in [source.filter(|p| *p != Path::new("-")), v.look.as_deref()]
        .into_iter()
        .flatten()
    {
        if path.exists() && input.canonicalize()? == path.canonicalize()? {
            return Err(Diagnostic::new(
                "same_file",
                json!({}),
                "input and output must differ",
            ));
        }
    }
    let mode = match format {
        None if v.styled => {
            return Err(Diagnostic::new(
                "format",
                json!({"need":"glb gltf"}),
                "--styled selects a glTF scene",
            ));
        }
        None => Mode::Png {
            look: Box::new(v.settings()?),
            report_device: v.device.is_some(),
        },
        Some(f @ (Format::Glb | Format::Gltf)) if visual => {
            if v.pass.is_some()
                || v.view.as_ref().is_some_and(|s| s.contains(':'))
                || v.samples.is_some()
                || v.threads.is_some()
                || v.device.is_some()
                || v.exposure.is_some()
                || v.bounces.is_some()
                || v.denoise
                || v.transparent
            {
                return Err(Diagnostic::new(
                    "format",
                    json!({"need":"png"}),
                    "image pass, device, exposure, sampling and threads require a PNG",
                ));
            }
            Mode::Styled(f, Box::new(v.settings()?))
        }
        Some(_) if visual => {
            return Err(Diagnostic::new(
                "format",
                json!({"need":"png glb gltf"}),
                "visual options require PNG, GLB or glTF",
            ));
        }
        Some(f) => Mode::Model(f),
    };
    Ok(Some(Target {
        path,
        mode,
        meshopt: v.meshopt,
    }))
}

pub fn wants_image(target: Option<&Target<'_>>) -> bool {
    target.is_some_and(|t| matches!(t.mode, Mode::Png { .. }))
}

pub fn with_image(mut stats: Value, image: Option<&Value>) -> Value {
    if let Some(i) = image {
        stats["image"] = i.clone();
    }
    stats
}

pub fn export(scene: Option<&Scene>, target: Option<&Target<'_>>) -> Result<Option<Value>> {
    let Some(Target {
        path,
        mode,
        meshopt,
    }) = target
    else {
        return Ok(None);
    };
    let scene = scene.ok_or(theo_io::ExportError::EmptyResult)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(parent)?;
    let stats = crate::meshopt::write(tmp.as_file_mut(), *meshopt, |writer| {
        Ok(match mode {
            Mode::Model(f) => {
                scene.write(*f, writer)?;
                None
            }
            Mode::Styled(f, look) => {
                theo_render::write_gltf(scene, look, *f, writer)?;
                None
            }
            Mode::Png {
                look,
                report_device,
            } => {
                let image = theo_render::render(scene, look)?;
                image.write_png(writer)?;
                Some(image_stats(&image, look, *report_device))
            }
        })
    })?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(stats)
}
