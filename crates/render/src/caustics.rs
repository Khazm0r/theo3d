//! Directional caustics. Trace power from a finite patch perpendicular to
//! the sun, then reconstruct the density of transmitted paths at receivers.
//! Camera paths keep their own sampling sequence. Both integrators use the
//! very same map, including the world-space phase of moving water.
use crate::{
    Error, Image, Look, Pass, Ray, Result, Vec3,
    brdf::Basis,
    camera::Space,
    image,
    lighting::{Lighting, Shading, ShadingPoint},
    optics::Glass,
    sample::Samples,
    world::{Kind, Light, World},
};
use serde::Deserialize;

/// Maximum number of emitted light paths in a single beauty pass.
pub const MAX_CAUSTIC_PHOTONS: usize = 1 << 24;
const CROSSINGS: usize = 8;

/// Optional light-space region in metres. The index selects one directional
/// source in `lights`. Its angular radius and power remain those of the look.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CausticsSpec {
    pub center: [f64; 3],
    pub size: f64,
    #[serde(default)]
    pub light: usize,
    #[serde(default = "resolution")]
    pub resolution: u32,
    #[serde(default = "samples")]
    pub samples: u32,
}
fn resolution() -> u32 {
    192
}
fn samples() -> u32 {
    16
}

impl CausticsSpec {
    pub(crate) fn queries(self) -> Result<u64> {
        if !(1e-6..=1e6).contains(&self.size) {
            return Err(Error::invalid(
                "caustics.size",
                "expected 0.000001..1000000 metres",
            ));
        }
        if !(16..=1024).contains(&self.resolution) {
            return Err(Error::invalid("caustics.resolution", "expected 16..1024"));
        }
        if !(1..=64).contains(&self.samples) {
            return Err(Error::invalid("caustics.samples", "expected 1..64"));
        }
        let count = self.photons();
        if count > MAX_CAUSTIC_PHOTONS {
            return Err(Error::Limit {
                resource: "caustic photons",
                max: MAX_CAUSTIC_PHOTONS,
            });
        }
        Ok((count * (CROSSINGS + 1)) as u64)
    }

    fn photons(self) -> usize {
        (self.resolution * self.resolution * self.samples) as usize
    }
}

// A texel starts a bounded list of distinct receivers. Compare tangent-plane
// depth at its centre, part and orientation: neighbouring points on a sloping
// bed agree, but a stone or bridge overhead gets its own lighting.
// Three vec4 rows as in gpu/caustics.wgsl. The incident direction's fourth
// word is the integer part key. Links are exact f32 indices (0 ends a chain,
// -1 restores straight visibility for a crowded footprint).
type Cell = [[f32; 4]; 3];
const MAX_LAYERS: usize = 16;
const MAX_RECORDS: usize = (128 << 20) / size_of::<Cell>();
const EMPTY: Cell = [[0.; 4]; 3];

fn matching(cell: &Cell, part: u32, depth: f64, normal: Vec3) -> bool {
    cell[1][3].to_bits() == part
        && (depth - cell[0][3] as f64).abs() < 0.75
        && normal.dot(vector(cell[2])) > 0.5
}

fn vector(row: [f32; 4]) -> Vec3 {
    Vec3::new(row[0] as f64, row[1] as f64, row[2] as f64)
}

pub(crate) struct Field {
    pub spec: CausticsSpec,
    pub center: Vec3,
    pub frame: Basis,
    pub scale: f64,
    pub cells: Vec<Cell>,
    deposited: usize,
    overflow: usize,
}

#[derive(Clone, Copy)]
struct Photon {
    pos: Vec3,
    part: u32,
    ng: Vec3,
    flux: Vec3,
    light: Vec3,
}

#[derive(Default)]
pub(crate) struct Contribution {
    pub replace: f64,
    pub flux: Vec3,
    pub light: Vec3,
}

impl World {
    pub(crate) fn trace_light(&mut self, trace: &impl Shading, look: &Look) -> Result<()> {
        if let Some(mut map) = self.caustics.take() {
            map.build(&Lighting { trace, world: self }, look)?;
            self.caustics = Some(map);
        }
        Ok(())
    }

    pub(crate) fn report(&self, mut image: Image) -> Image {
        if let Some(c) = &self.caustics {
            image.renderer["caustics"] = serde_json::json!({
                "prepass": "cpu", "light": c.spec.light,
                "resolution": c.spec.resolution, "samples": c.spec.samples,
                "emitted": c.spec.photons(), "deposited": c.deposited,
                "overflow_cells": c.overflow, "map_bytes": c.cells.len()*size_of::<Cell>(),
            });
        }
        image
    }
}

impl Field {
    pub(crate) fn new(look: &Look, space: Space, lights: &[Light]) -> Result<Option<Self>> {
        let Some(spec) = look.caustics else {
            return Ok(None);
        };
        spec.queries()?;
        let Some(Kind::Sun { frame, .. }) = lights.get(spec.light).map(|l| &l.kind) else {
            return Err(Error::invalid(
                "caustics.light",
                "expected the index of a directional light (from)",
            ));
        };
        let center = space.local(Vec3::from_array(spec.center));
        let side = spec.size / space.unit;
        if !center.is_finite() || center.abs().max_element() > 1e4 {
            return Err(Error::invalid(
                "caustics.center",
                "expected a finite position near the scene",
            ));
        }
        if !(1e-7..=1e4).contains(&side) {
            return Err(Error::invalid(
                "caustics.size",
                "region outside supported scene scale",
            ));
        }
        Ok((look.pass == Pass::Beauty).then_some(Self {
            spec,
            center,
            frame: *frame,
            scale: spec.resolution as f64 / side,
            cells: vec![],
            deposited: 0,
            overflow: 0,
        }))
    }

    fn coords(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            p.dot(self.frame.x),
            p.dot(self.frame.y),
            p.dot(self.frame.n),
        )
    }

    fn build<T: Shading>(&mut self, stage: &Lighting<'_, T>, look: &Look) -> Result<()> {
        let n = self.spec.resolution as usize;
        self.cells.resize(n * n, EMPTY);
        let seq = Samples::new(self.spec.samples, look.seed ^ 0x672c_91ab);
        let workers = image::workers(look);
        // Parallel tracing, deterministic ordered reduction. Scratch memory
        // is bounded independently of resolution, sample count and threads.
        const BLOCK: usize = 256;
        const BATCH: usize = BLOCK * 512;
        let count = self.spec.photons();
        for start in (0..count).step_by(BATCH) {
            let end = (start + BATCH).min(count);
            let mut chunks = vec![Vec::new(); (end - start).div_ceil(BLOCK)];
            let threads = workers.min(chunks.len());
            image::rows(&mut chunks, 1, threads, |i, slice| {
                let first = start + i * BLOCK;
                for k in first..(first + BLOCK).min(end) {
                    if let Some(photon) = self.follow(stage, &seq, k) {
                        slice[0].push(photon);
                    }
                }
            })?;
            for photon in chunks.into_iter().flatten() {
                self.splat(photon);
            }
        }
        Ok(())
    }

    fn follow<T: Shading>(
        &self,
        stage: &Lighting<'_, T>,
        seq: &Samples,
        k: usize,
    ) -> Option<Photon> {
        let n = self.spec.resolution;
        let i = k as u32 / self.spec.samples;
        let s = k % self.spec.samples as usize;
        let mut stream = seq.stream(i, s);
        let [a, b] = seq.offsets()[s];
        let anchor = self.center
            + (self.frame.x * ((i % n) as f64 + a - 0.5 * n as f64)
                + self.frame.y * ((i / n) as f64 + b - 0.5 * n as f64))
                / self.scale;
        let sun = &stage.world.lights[self.spec.light];
        let (towards, _, _) = sun.sample(anchor, stage.world.unit, &mut stream)?;
        // All placed geometry is in the normalised scene cube. Start before
        // its bounding sphere, even when the light patch is inside the model.
        let mut ray = Ray {
            origin: anchor + towards * (2. + anchor.length()),
            dir: -towards,
        };
        // lamp.rgb already includes power, colour and disk normalisation.
        // Each sample carries the projected area of its emission stratum.
        let mut flux = Vec3::splat(towards.dot(self.frame.n) / self.spec.samples as f64);
        let mut medium: Option<Glass> = None;
        let mut bent = false;
        for step in 0..=CROSSINGS {
            let hit = stage.intersect(ray, false)?;
            if let Some(g) = medium {
                flux *= g.absorb(hit.p.distance(ray.origin) * stage.world.unit);
            }
            let Some(glass) = hit.optics.glass else {
                if !bent || hit.ng.dot(ray.dir) >= 0. {
                    return None;
                }
                let pos = self.coords(hit.p - self.center) * self.scale;
                let ng = self.coords(hit.ng);
                if pos.abs().max_element() >= 0.5 * n as f64 || ng.z.abs() <= 0.1 {
                    return None;
                }
                return Some(Photon {
                    pos,
                    part: hit.part,
                    ng,
                    flux,
                    light: -ray.dir,
                });
            };
            if step == CROSSINGS {
                return None;
            }
            let (iface, _, entering) =
                Lighting::<T>::interface(&hit, glass, &mut stream, hit.smooth);
            let dir = if let Some(t) = iface.transmitted {
                bent |= glass.ior != 1.;
                flux *= 1. - iface.fresnel;
                if entering {
                    if let Some(coat) = hit.optics.coat {
                        flux *= 1. - coat.share(hit.material.nv);
                    }
                    flux *= hit.base * glass.amount;
                    medium = Some(glass);
                } else {
                    medium = None;
                }
                t
            } else {
                // A total internal reflection stays in the same medium.
                iface.reflection
            };
            if flux.max_element() <= 1e-12 {
                return None;
            }
            ray = hit.spawn(dir.normalize());
        }
        None
    }

    fn footprint(&self, pos: Vec3, ng: Vec3) -> impl Iterator<Item = (usize, f64, f64)> + use<> {
        let n = self.spec.resolution as i32;
        let x = pos.x + 0.5 * (n - 1) as f64;
        let y = pos.y + 0.5 * (n - 1) as f64;
        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        (0..4).filter_map(move |i| {
            let u = ix + (i & 1);
            let v = iy + (i >> 1);
            if u < 0 || v < 0 || u >= n || v >= n {
                return None;
            }
            let dx = x - u as f64;
            let dy = y - v as f64;
            let z = pos.z + (ng.x * dx + ng.y * dy) / ng.z;
            Some(((v * n + u) as usize, z, (1. - dx.abs()) * (1. - dy.abs())))
        })
    }

    fn receiver(&mut self, first: usize, p: Photon, depth: f64) -> Option<usize> {
        if self.cells[first][2][3] < 0. {
            return None;
        }
        let mut i = first;
        for layer in 1..=MAX_LAYERS {
            let cell = &self.cells[i];
            if cell[2][2] == 0. || matching(cell, p.part, depth, p.ng) {
                return Some(i);
            }
            if cell[2][3] > 0. {
                i = cell[2][3] as usize;
            } else if layer < MAX_LAYERS && self.cells.len() < MAX_RECORDS {
                let next = self.cells.len();
                self.cells.push(EMPTY);
                self.cells[i][2][3] = next as f32;
                return Some(next);
            } else {
                break;
            }
        }
        self.cells[first][2][3] = -1.;
        self.overflow += 1;
        None
    }

    fn splat(&mut self, p: Photon) {
        self.deposited += 1;
        for (index, depth, weight) in self.footprint(p.pos, p.ng) {
            if weight <= 0. {
                continue;
            }
            let Some(i) = self.receiver(index, p, depth) else {
                continue;
            };
            let layer = &mut self.cells[i];
            let flux = p.flux * weight;
            let dir = p.light * flux.max_element();
            for c in 0..3 {
                layer[0][c] += flux[c] as f32;
                layer[1][c] += dir[c] as f32;
            }
            if layer[2][2] == 0. {
                layer[0][3] = depth as f32;
                layer[1][3] = f32::from_bits(p.part);
                layer[2][..3].copy_from_slice(&p.ng.as_vec3().to_array());
            }
        }
    }

    pub(crate) fn gather(&self, p: &ShadingPoint) -> Contribution {
        let pos = self.coords(p.p - self.center) * self.scale;
        let ng = self.coords(p.ng);
        // Avoid projecting a grazing receiver onto a line. Ease into the
        // existing visibility estimator in a guard band along all six faces.
        let margin = 0.5 - pos.abs().max_element() / self.spec.resolution as f64;
        let mix = (8. * margin).clamp(0., 1.) * ((ng.z.abs() - 0.1) * 5.).clamp(0., 1.);
        if mix <= 0. {
            return Contribution::default();
        }
        let mut flux = Vec3::ZERO;
        let mut dir = Vec3::ZERO;
        let mut blend = mix;
        for (index, depth, weight) in self.footprint(pos, ng) {
            let mut cell = &self.cells[index];
            if cell[2][3] < 0. {
                blend -= weight * mix;
                continue;
            }
            for _ in 0..MAX_LAYERS {
                if matching(cell, p.part, depth, ng) {
                    flux += vector(cell[0]) * weight;
                    dir += vector(cell[1]) * weight;
                    break;
                }
                if cell[2][3] == 0. {
                    break;
                }
                cell = &self.cells[cell[2][3] as usize];
            }
        }
        let light = dir.normalize_or_zero();
        // Flux is per projected area. Convert to irradiance per receiver
        // area, cancelling the incident cosine already in Brdf::eval.
        let scale = mix * ng.z.abs() / p.ng.dot(light).max(1e-6);
        Contribution {
            replace: blend.max(0.),
            flux: flux * scale,
            light,
        }
    }
}
