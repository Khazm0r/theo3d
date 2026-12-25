//! Native CPU and Vulkan renderer. All geometry enters through a validated Theo scene.
mod backend;
pub use backend::{Device, devices};
mod air;
mod atlas;
#[cfg(feature = "gpu")]
mod gpu;
pub use air::{AtmosphereSpec, GoboSpec, SpotSpec};
mod bloom;
pub use bloom::BloomSpec;
mod brdf;
mod bvh;
pub use atlas::AtlasOptions;
mod camera;
mod caustics;
pub use caustics::{CausticsSpec, MAX_CAUSTIC_PHOTONS};
mod color;
mod detail;
mod error;
mod optics;
mod picture;
/// Patterns and ageing as shader code, shared by Vulkan and exported scenes.
pub const CRAFT: &str = include_str!("detail/craft.glsl");
pub use detail::{AgeSpec, DepositSpec, DetailSpec, FinishPattern, FlowSpec, WeatherSpec};
pub use optics::{CoatSpec, Transmission};
mod filter;
mod gltf;
mod ground;
pub use ground::{
    COVERS, Cover, GroundMap, GroundSpec, Growth, Layer, Season, Soil, TILE, TURN, blade_colors,
    broad, numbers_png, patch_share, tiles_png,
};
mod image;
mod indirect;
pub use indirect::{GuideSpec, IndirectSpec, SkySpec};
mod lighting;
mod material;
mod mesh;
mod mist;
pub use mist::MistSpec;
mod sample;
pub use sample::Sampling;
mod shadow;
mod strict;
mod studio;
pub use studio::{AreaSpec, FilmSpec, LensSpec};
mod surface;
#[cfg(test)]
mod tests;
mod texture;
mod world;

pub use camera::{Camera, CameraSpec};
pub use color::Color;
pub use error::{Error, Result};
pub use gltf::{
    Contact, Face, GameMaterials, GameStats, JoinedMesh, LayoutGroup, LayoutNode, Library, Loose,
    Probe, Swatches, write_game_glb, write_gltf,
};
pub use image::{
    Image, MAX_PIXELS, MAX_RAYS, MAX_SAMPLES, MAX_SIDE, MAX_WORKERS, Pass, write_rgba,
};
pub use material::{Mapping, MaterialSpec};
use mesh::{Geometry, Trace};
pub use picture::{MAX_PICTURE_PIXELS, MAX_PICTURE_SIDE, Picture};
pub use texture::{Pattern, TextureSpec};
use theo_geom::Vec3;
use theo_io::Scene;
pub use world::{LightSpec, MAX_LIGHTS};

#[derive(Clone, Copy, Debug)]
struct Ray {
    origin: Vec3,
    dir: Vec3,
}

/// Visual settings are independent of the model language. Reject typos at
/// the boundary, before allocating render targets or building surfaces.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub device: Device,
    pub size: [u32; 2],
    #[serde(deserialize_with = "strict::object")]
    pub camera: CameraSpec,
    #[serde(deserialize_with = "strict::materials")]
    pub materials: Vec<MaterialSpec>,
    #[serde(deserialize_with = "strict::lights")]
    pub lights: Vec<LightSpec>,
    pub background: Color,
    pub ground: Option<Color>,
    pub transparent: bool,
    pub exposure: f64,
    pub contrast: f64,
    #[serde(deserialize_with = "strict::optional")]
    pub film: Option<FilmSpec>,
    pub direct_limit: f64,
    #[serde(deserialize_with = "strict::optional")]
    pub atmosphere: Option<AtmosphereSpec>,
    pub environment: f64,
    #[serde(deserialize_with = "strict::optional")]
    pub sky: Option<SkySpec>,
    #[serde(deserialize_with = "strict::object")]
    pub indirect: IndirectSpec,
    /// Optional forward light transport through glass and water.
    #[serde(deserialize_with = "strict::optional")]
    pub caustics: Option<CausticsSpec>,
    /// Elapsed seconds for world-space flow and atmospheric drift.
    pub time: f64,
    pub occlusion: f64,
    pub bounces: u32,
    pub denoise: bool,
    #[serde(deserialize_with = "strict::optional")]
    pub bloom: Option<BloomSpec>,
    pub indirect_limit: f64,
    pub samples: u32,
    pub sampling: Sampling,
    pub threads: Option<usize>,
    pub seed: u32,
    pub pass: Pass,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            device: Device::Cpu,
            size: [640, 640],
            camera: CameraSpec::default(),
            materials: vec![],
            lights: world::studio(),
            background: Color::Hex("17202d".into()),
            ground: None,
            transparent: false,
            exposure: 0.,
            contrast: 1.,
            film: None,
            direct_limit: 0.,
            atmosphere: None,
            environment: 0.66,
            sky: None,
            indirect: IndirectSpec::default(),
            caustics: None,
            time: 0.,
            occlusion: 0.64,
            bounces: 0,
            denoise: false,
            bloom: None,
            indirect_limit: 0.,
            samples: 4,
            sampling: Sampling::default(),
            threads: None,
            seed: 0,
            pass: Pass::Beauty,
        }
    }
}

impl Look {
    pub fn parse(json: &str) -> Result<Self> {
        const MAX_BYTES: usize = 8 * 1024 * 1024;
        if json.len() > MAX_BYTES {
            return Err(Error::Limit {
                resource: "look bytes",
                max: MAX_BYTES,
            });
        }
        let mut d = serde_json::Deserializer::from_str(json);
        let strict::Object(look) = serde_path_to_error::deserialize(&mut d)
            .map_err(|e| Error::syntax(e.path().to_string(), e.inner()))?;
        d.end().map_err(|e| Error::syntax("look".into(), &e))?;
        Ok(look)
    }
}

/// Render from a validated solid assembly. No files are opened here.
pub fn render(scene: &Scene, look: &Look) -> Result<Image> {
    image::limits(look)?;
    let camera = Camera::new(scene, &look.camera, look.size)?;
    let mut world = world::World::new(scene, camera.space, look)?;
    let mut palette = material::Palette::new(
        scene,
        look,
        matches!(look.pass, Pass::Albedo | Pass::Beauty),
    )?;
    for finish in &mut palette.materials {
        finish.effects.set_time(look.time);
    }
    let g = Geometry::new(scene, camera.space)?;
    let surface = matches!(look.pass, Pass::Normal | Pass::Albedo | Pass::Beauty).then(|| {
        surface::Surface::new(&g, scene, camera.space, &palette, look.pass != Pass::Albedo)
    });
    // A pure Vulkan render still skips the CPU index unless light tracing
    // needs it. Keep the same index for a CPU render or automatic fallback.
    let mut index = None;
    if world.caustics.is_some() {
        let trace = index.insert(bvh::Index::new(&g)).trace(&g);
        world.trace_light(
            &lighting::Single {
                g: &g,
                space: camera.space,
                trace: &trace,
                palette: &palette,
                surface: surface.as_ref().expect("beauty has corners"),
            },
            look,
        )?;
    }
    let image = backend::choose(
        look,
        #[cfg(feature = "gpu")]
        || {
            gpu::render(
                gpu::Packed::single(&g, surface.as_ref(), &palette)?,
                camera,
                &world,
                look,
            )
        },
        || {
            let index = index.get_or_insert_with(|| bvh::Index::new(&g));
            let trace = index.trace(&g);
            if look.pass == Pass::Beauty {
                let stage = lighting::Lighting {
                    trace: lighting::Single {
                        g: &g,
                        space: camera.space,
                        trace: &trace,
                        palette: &palette,
                        surface: surface.as_ref().expect("beauty has corners"),
                    },
                    world: &world,
                };
                if look.reconstruct() {
                    return filter::render(&stage, camera, look);
                }
                return image::raster(look, camera, &world, |ray, stream| {
                    stage.sample(ray, stream).map(|p| p.0)
                });
            }
            image::raster(look, camera, &world, |ray, _| {
                let h = trace.nearest(ray, f64::INFINITY)?;
                let face = h.face as usize;
                Some(match look.pass {
                    Pass::Beauty => unreachable!(),
                    Pass::Mask => Vec3::ONE,
                    Pass::Id => Vec3::splat(g.faces[face].part as f64 + 1.),
                    Pass::Depth => Vec3::splat(
                        (camera.far - camera.depth(g.point(h))) / (camera.far - camera.near),
                    ),
                    Pass::Normal | Pass::Albedo => {
                        let s = surface.as_ref()?;
                        let m = palette.get(g.faces[face].part);
                        let n = s.normal(h);
                        let base = s.color(h, m);
                        let at = camera.space.world(g.point(h));
                        let site = detail::Site::still(at).with(s.marks(h), h.bary);
                        let (base, n, _, _) = m.effects.surface(
                            at,
                            n,
                            base,
                            [m.roughness, m.metal],
                            g.normals[face],
                            -ray.dir,
                            &site,
                        );
                        if look.pass == Pass::Normal { n } else { base }
                    }
                })
            })
        },
    )?;
    Ok(world.report(image))
}
