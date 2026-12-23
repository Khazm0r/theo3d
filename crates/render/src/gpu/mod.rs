//! Native Vulkan ray queries through a safe, feature-gated wgpu API.
//! Driver discovery is deliberately separate from model construction.
mod pack;
mod soils;
mod translate;
use crate::{Camera, Error, Image, Look, Pass, Result, Vec3, filter, image, world::World};
pub(crate) use pack::Packed;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use wgpu::{BufferUsages as Usage, Device, Features, util::DeviceExt};

const PARTS: &str = concat!(
    include_str!("types.wgsl"),
    "\n",
    include_str!("material.wgsl"),
    "\n",
    include_str!("soils.wgsl"),
    "\n",
    include_str!("trace.wgsl"),
    "\n",
    include_str!("light.wgsl"),
    "\n",
    include_str!("caustics.wgsl"),
    include_str!("path.wgsl"),
    "\n",
    include_str!("film.wgsl"),
);
fn shader() -> String {
    format!("{PARTS}\n{}", translate::wgsl(crate::CRAFT))
}

fn failure(text: impl std::fmt::Display) -> Error {
    Error::invalid(
        "device",
        text.to_string().chars().take(1800).collect::<String>(),
    )
}

fn features() -> Features {
    Features::EXPERIMENTAL_RAY_TRACING_ACCELERATION_STRUCTURE | Features::EXPERIMENTAL_RAY_QUERY
}
fn adapters() -> Vec<wgpu::Adapter> {
    if !wgpu::Instance::enabled_backend_features().contains(wgpu::Backends::VULKAN) {
        return Vec::new();
    }
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..Default::default()
    });
    let mut list = instance.enumerate_adapters(wgpu::Backends::VULKAN);
    list.sort_by_key(|a| match a.get_info().device_type {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        _ => 3,
    });
    list
}
fn usable(a: &wgpu::Adapter) -> bool {
    a.get_info().device_type != wgpu::DeviceType::Cpu
        && a.features().contains(features())
        && a.limits().max_acceleration_structures_per_shader_stage > 0
}
pub(crate) fn devices() -> Value {
    let list = adapters()
        .into_iter()
        .map(|a| {
            let i = a.get_info();
            json!({"name":i.name,"type":format!("{:?}",i.device_type),
            "driver":i.driver,"backend":"vulkan","ray_query":usable(&a)})
        })
        .collect::<Vec<_>>();
    json!({"cpu":true,"gpu_build":true,"adapters":list})
}

struct Runtime {
    name: String,
    device: Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    error: Arc<Mutex<Option<String>>>,
}
impl Runtime {
    fn connect() -> Result<Self> {
        let mut last = None;
        let mut candidates = adapters();
        candidates.retain(usable);
        if let Some(name) = std::env::var_os("THEO_GPU") {
            let filter = name.to_string_lossy().trim().to_lowercase();
            if !filter.is_empty() {
                candidates.retain(|a| a.get_info().name.to_lowercase().contains(&filter));
                if candidates.len() != 1 {
                    return Err(failure(
                        "THEO_GPU must match exactly one ray-query adapter. Inspect theo info --devices",
                    ));
                }
            }
        }
        for adapter in &candidates {
            let supported = adapter.limits();
            let mut limits =
                wgpu::Limits::default().using_acceleration_structure_values(supported.clone());
            // The texture binding can also contain tangent frames. A full
            // 32 Mi-texel world uses 128 MiB plus at most 48 bytes per stored
            // triangle (one million). Request headroom only where supported.
            limits.max_storage_buffer_binding_size = supported
                .max_storage_buffer_binding_size
                .min(192 * 1024 * 1024)
                .min(limits.max_buffer_size as u32);
            let request = adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Theo ray tracing"),
                required_features: features(),
                required_limits: limits,
                ..Default::default()
            });
            let (device, queue) = match pollster::block_on(request) {
                Ok(pair) => pair,
                Err(e) => {
                    last = Some(failure(e));
                    continue;
                }
            };
            let name = adapter.get_info().name;
            let error = Arc::new(Mutex::new(None));
            let slot = error.clone();
            device.on_uncaptured_error(Box::new(move |e| {
                slot.lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get_or_insert_with(|| e.to_string());
            }));
            let slot = error.clone();
            device.set_device_lost_callback(move |_, why| {
                slot.lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get_or_insert_with(|| format!("lost graphics device: {why}"));
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Theo material integrator"),
                source: wgpu::ShaderSource::Wgsl(shader().into()),
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Theo ray queries"),
                layout: None,
                module: &shader,
                entry_point: Some("integrate"),
                compilation_options: Default::default(),
                cache: None,
            });
            let rt = Self {
                name,
                device,
                queue,
                pipeline,
                error,
            };
            if let Err(e) = rt.check() {
                last = Some(e);
                continue;
            }
            return Ok(rt);
        }
        Err(last.unwrap_or_else(|| {
            failure("no Vulkan adapter supports hardware ray queries, use --device cpu or auto")
        }))
    }
    fn check(&self) -> Result<()> {
        if let Some(msg) = self
            .error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            return Err(failure(msg));
        }
        Ok(())
    }
    fn input(&self, label: &str, bytes: &[u8], usage: Usage) -> Result<wgpu::Buffer> {
        if bytes.is_empty()
            || bytes.len() > self.device.limits().max_storage_buffer_binding_size as usize
        {
            return Err(failure(format!(
                "{label}: {} bytes, GPU storage binding limit {} bytes",
                bytes.len(),
                self.device.limits().max_storage_buffer_binding_size
            )));
        }
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage,
            });
        self.check()?;
        Ok(buffer)
    }
    fn encoder(&self) -> wgpu::CommandEncoder {
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Theo compute"),
            })
    }
    fn build(&self, packed: &Packed, vertices: &wgpu::Buffer) -> Result<wgpu::Tlas> {
        let device = &self.device;
        let mode = wgpu::AccelerationStructureUpdateMode::Build;
        let flags = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
        let size = packed.vertices.len() as u32;
        // The indices are global. Every mesh starts at its first triangle in
        // the index buffer. Shader-side primitive indices remain mesh-local.
        let indices = self.input(
            "triangle indices",
            bytemuck::cast_slice(&(0..size).collect::<Vec<u32>>()),
            Usage::BLAS_INPUT,
        )?;
        let sizes = packed
            .meshes
            .iter()
            .map(|&(_, count)| wgpu::BlasTriangleGeometrySizeDescriptor {
                vertex_format: wgpu::VertexFormat::Float32x3,
                vertex_count: size,
                index_count: Some(count * 3),
                index_format: Some(wgpu::IndexFormat::Uint32),
                flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
            })
            .collect::<Vec<_>>();
        let mut meshes = Vec::with_capacity(sizes.len());
        for desc in &sizes {
            meshes.push(device.create_blas(
                &wgpu::CreateBlasDescriptor {
                    label: Some("Theo prototype"),
                    flags,
                    update_mode: mode,
                },
                wgpu::BlasGeometrySizeDescriptors::Triangles {
                    descriptors: vec![desc.clone()],
                },
            ));
            self.check()?;
        }
        let entries = meshes
            .iter()
            .zip(&sizes)
            .zip(&packed.meshes)
            .map(|((blas, size), &(first, _))| wgpu::BlasBuildEntry {
                blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![
                    wgpu::BlasTriangleGeometry {
                        size,
                        vertex_buffer: vertices,
                        first_vertex: 0,
                        vertex_stride: 16,
                        index_buffer: Some(&indices),
                        first_index: Some(first * 3),
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    },
                ]),
            })
            .collect::<Vec<_>>();
        let mut scene = device.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("Theo placements"),
            flags,
            update_mode: mode,
            max_instances: packed.transforms.len() as u32,
        });
        self.check()?;
        for (i, p) in packed.transforms.iter().enumerate() {
            scene[i] = Some(wgpu::TlasInstance::new(
                &meshes[p.mesh],
                p.transform,
                i as u32,
                255,
            ));
        }
        let mut encoder = self.encoder();
        encoder.build_acceleration_structures(&entries, [&scene]);
        self.queue.submit([encoder.finish()]);
        self.check()?;
        Ok(scene)
    }
    fn trace(&self, packed: &Packed, camera: Camera, world: &World, look: &Look) -> Result<Image> {
        use bytemuck::cast_slice;
        let device = &self.device;
        let [w, h] = look.size;
        let samples = look.sample_count();
        let count = (w * h) as usize;
        let stride = look.pass.format().2;
        let reconstruct = look.pass == Pass::Beauty && look.reconstruct();
        let mut pixels = if reconstruct {
            Vec::new()
        } else {
            vec![0u8; count * stride]
        };
        let mut frame = if reconstruct {
            vec![filter::Pixel::default(); count]
        } else {
            Vec::new()
        };
        let mut params = pack::uniforms(camera, world, look, packed.transmission);
        let uniforms = self.input(
            "camera",
            cast_slice(&params),
            Usage::UNIFORM | Usage::COPY_DST,
        )?;
        let vertices = self.input(
            "positions",
            cast_slice(&packed.vertices),
            Usage::STORAGE | Usage::BLAS_INPUT,
        )?;
        let scene = self.build(packed, &vertices)?;
        let faces = self.input("faces", cast_slice(&packed.faces), Usage::STORAGE)?;
        let placements = self.input(
            "instances",
            cast_slice(&[&packed.placements[..], &packed.origins].concat()),
            Usage::STORAGE,
        )?;
        let mats = self.input("materials", cast_slice(&packed.materials), Usage::STORAGE)?;
        let bytes = if packed.texels.is_empty() {
            &[0u8; 4][..]
        } else {
            cast_slice(&packed.texels)
        };
        let texels = self.input("textures", bytes, Usage::STORAGE)?;
        let paths = self.input("paths", cast_slice(&pack::sequence(look)), Usage::STORAGE)?;
        let caustics = self.input(
            "caustics",
            world
                .caustics
                .as_ref()
                .map_or(&[0u8; 48][..], |map| cast_slice(&map.cells)),
            Usage::STORAGE,
        )?;
        // Strips bound memory independently of the output resolution. Separate
        // launches bound time spent in a single submission on a display GPU.
        let rows = (131072 / w).min(h);
        let cap = 64 * u64::from(rows * w);
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Theo strip"),
                usage,
                size: cap,
                mapped_at_creation: false,
            })
        };
        let result = buffer(Usage::STORAGE | Usage::COPY_SRC);
        let staging = buffer(Usage::COPY_DST | Usage::MAP_READ);
        self.check()?;
        let entries = [
            uniforms.as_entire_binding(),
            scene.as_binding(),
            vertices.as_entire_binding(),
            faces.as_entire_binding(),
            placements.as_entire_binding(),
            mats.as_entire_binding(),
            texels.as_entire_binding(),
            paths.as_entire_binding(),
            result.as_entire_binding(),
            caustics.as_entire_binding(),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect::<Vec<_>>();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Theo studio"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        self.check()?;
        let workers = image::workers(look);
        let scour = world.atmosphere.map_or(0, |a| {
            a.steps * world.lights.iter().filter(|l| l.volume > 0.).count() as u32
        });
        let effort =
            (1 + world.bounces * world.paths) * (crate::world::lamp_rays(look) as u32 + 1) + scour;
        let batch = if look.pass == Pass::Beauty {
            (160 / effort).clamp(1, 16)
        } else {
            32
        };
        for top in (0..h).step_by(rows as usize) {
            let height = rows.min(h - top);
            let len = u64::from(height * w) * 64;
            for first in (0..samples).step_by(batch as usize) {
                let end = (first + batch).min(samples);
                params[2] = [top, height, first, end].map(f32::from_bits);
                self.queue.write_buffer(&uniforms, 0, cast_slice(&params));
                let mut encoder = self.encoder();
                {
                    let mut pass =
                        encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &group, &[]);
                    pass.dispatch_workgroups(w.div_ceil(8), height.div_ceil(8), 1);
                }
                if end == samples {
                    encoder.copy_buffer_to_buffer(&result, 0, &staging, 0, len);
                }
                let index = self.queue.submit([encoder.finish()]);
                self.check()?;
                if end < samples && (first / batch) % 8 == 7 {
                    device
                        .poll(wgpu::PollType::WaitForSubmissionIndex(index))
                        .map_err(failure)?;
                    self.check()?;
                }
            }
            let slice = staging.slice(..len);
            let (send, recv) = std::sync::mpsc::sync_channel(1);
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = send.send(r);
            });
            device.poll(wgpu::PollType::Wait).map_err(failure)?;
            self.check()?;
            recv.recv().map_err(failure)?.map_err(failure)?;
            {
                let raw = slice.get_mapped_range();
                let data = bytemuck::try_cast_slice::<u8, f32>(&raw).map_err(failure)?;
                if !data.chunks_exact(16).all(|s| {
                    (s[15] == 1. || s[15] == 2.)
                        && (0.0..=samples as f32).contains(&s[7])
                        && s[..11].iter().chain(&s[12..15]).all(|x| x.is_finite())
                }) {
                    return Err(failure("incomplete or non-finite GPU path result"));
                }
                let a = (w * top) as usize;
                let b = a + (w * height) as usize;
                if reconstruct {
                    for (dst, s) in frame[a..b].iter_mut().zip(data.chunks_exact(16)) {
                        *dst = filter::Pixel::from_gpu(s, camera, h);
                    }
                } else {
                    image::rows(
                        &mut pixels[a * stride..b * stride],
                        stride * w as usize,
                        workers.min(height as usize),
                        |j, row| {
                            let start = j * w as usize * 16;
                            for (out, s) in row
                                .chunks_exact_mut(stride)
                                .zip(data[start..].chunks_exact(16))
                            {
                                let v = Vec3::new(s[0] as f64, s[1] as f64, s[2] as f64);
                                image::store(look.pass, out, v, s[7] as u32, samples, world);
                            }
                        },
                    )?;
                }
            }
            staging.unmap();
        }
        let mut image = if reconstruct {
            filter::finish(frame, camera, look, world)?
        } else {
            Image {
                size: look.size,
                pass: look.pass,
                camera,
                samples,
                workers,
                pixels,
                renderer: Value::Null,
            }
        };
        image.renderer = json!({"device":"gpu","backend":"vulkan","adapter":self.name,
            "ray_query":true,"precision":"f32","postprocess":"cpu",
            "unique_meshes":packed.meshes.len(),"stored_triangles":packed.faces.len(),
            "instances":packed.placements.len(),"primary_rays":count*samples as usize,
            "dispatches":h.div_ceil(rows)*samples.div_ceil(batch)});
        Ok(image)
    }
}

/// A process reuses its native pipeline. A failed runtime is discarded.
/// Serialising local render sessions bounds concurrent GPU allocations.
pub(crate) fn render(data: Packed, camera: Camera, world: &World, look: &Look) -> Result<Image> {
    static RUNTIME: Mutex<Option<Runtime>> = Mutex::new(None);
    let mut slot = RUNTIME.lock().unwrap_or_else(|p| p.into_inner());
    if slot.is_none() {
        *slot = Some(Runtime::connect()?);
    }
    let result = slot.as_ref().unwrap().trace(&data, camera, world, look);
    if result.is_err() {
        *slot = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };

    #[test]
    fn native_integrator_validates_without_opening_a_driver() {
        let src = &super::shader();
        let module = wgsl::parse_str(src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
        Validator::new(
            ValidationFlags::all(),
            Capabilities::default() | Capabilities::RAY_QUERY,
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
        assert_eq!(module.entry_points.len(), 1);
        assert_eq!(module.entry_points[0].name, "integrate");
    }
}
