# Native GPU rendering

Theo 1.2 adds a second execution path to the native renderer. Theo evaluates the materials, lights, visibility, camera and scattering in its own [WGSL shaders](../crates/render/src/gpu). Hardware ray queries traverse the scene. The program runs locally without a window or a separate 3D application.

## Try it

Run from the root of the source tree. Replace `theo` with the path to your executable if necessary.

```sh
theo info --devices --check
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png
theo world examples/world/hamlet.json --preview --device auto --look examples/world/morning.json -o evening --stats
```

Read `check.renderer.device`. A value of `gpu` means the driver returned the expected mask for two real instances. The `adapters` list alone reports advertised capabilities. `check.matched_cpu_mask` also passes when `auto` used its CPU fallback. A strict hardware check for a particular workload is `theo 'b' --device gpu --size 64 --stats -o probe.png`.

| Selection | Behaviour |
| --- | --- |
| `cpu` | Default when no device is requested. Double-precision reference path. Skips adapter discovery. |
| `auto` | Attempts the GPU. A GPU error repeats the request on the CPU and adds `renderer.fallback`. CPU limits apply. |
| `gpu` | Requires Vulkan with acceleration structures and ray queries. Fails before publishing the image if unavailable. |

The default Cargo feature `gpu` includes [wgpu 26.0.1](https://docs.rs/wgpu/26.0.1/wgpu/) with its Vulkan backend. Hardware support and drivers vary. The two ray-tracing features are experimental in this API. Use `cargo install --locked --no-default-features --path .` for a CPU-only executable. It still accepts `auto` and reports its fallback. There is no software Vulkan adapter substitution for `gpu`.

The first usable discrete GPU is preferred over an integrated one. The optional process environment variable `THEO_GPU` selects exactly one capable adapter by case-insensitive name substring. An ambiguous or missing match is a device error. Unset the variable to restore automatic selection. Device discovery does not modify display or driver settings.

## Control a job

Set `"device":"auto"` in a look file, or pass `--device auto`. The flag overrides the file. The same flag works with `--preview` on `game`, `world` and `generate`. Geometry export, checks and agent measurements remain CPU operations. A device flag without an image is rejected. Look files containing a device field are still valid for styled GLB export.

| Command | Where to read the backend |
| --- | --- |
| PNG with `--stats` | `image.renderer` |
| `world --preview` | `full.preview.renderer` and `view.preview.renderer` |
| `game --preview` | `levels[i].renderer` |
| `generate --preview` | `renderer` |

A PNG command without an explicit `--device` keeps the old report when the resolved device is `cpu`. Specify `--device cpu` to request the CPU report. Directory manifests only add the device report when the request was `auto` or `gpu`. This keeps older CPU jobs stable. The GPU report includes the adapter, precision, input mesh count, stored triangle count, placement count, primary rays and number of dispatches. A primary ray can lead to many additional shadow, volume and bounce queries. CPU workers prepare the scene, reconstruct the result, apply optional bloom and tone mapping and write PNG files. The reported thread count describes CPU work.

## Set up a small studio

This complete look works on a 1 m cube. Save it as `studio.json`. Run `theo 'b' --look studio.json --stats -o studio.png`.

```json
{
  "device": "auto",
  "size": [640, 480],
  "samples": 24,
  "bounces": 3,
  "denoise": true,
  "camera": {
    "eye": [1.4, -2.6, 1.2], "target": [0, 0, 0], "fov": 38,
    "lens": {"radius": 0.016, "focus": 2.85}
  },
  "ground": "3c434b",
  "lights": [
    {"at": [1, -2, 3], "power": 38, "color": "ffe2bb",
     "area": {"size": [1.8, 0.8], "target": [0, 0, 0]}},
    {"from": [-1, 0.4, 0.6], "power": 1.4, "angle": 8, "color": "abcaff"}
  ],
  "materials": [{
    "color": "285e60", "roughness": 0.44, "metal": 0.35,
    "coat": {"weight": 0.55, "roughness": 0.18},
    "detail": {"pattern": "oxide", "scale": 3, "seed": 74,
      "deposit": {"color": "b38a51", "coverage": 0.34, "scale": 5,
                  "slope": 0.7, "roughness": 0.78, "bump": 0.17}}
  }],
  "film": {"toe": 0.012, "shoulder": 0.32, "saturation": 1, "bleach": 0.65},
  "direct_limit": 6,
  "indirect_limit": 2
}
```

* **Focus.** For a perspective camera, `lens.radius` is the aperture radius in metres. `focus` is the axial distance to a plane perpendicular to the optical axis. Keep the radius below the focus distance. Points on the plane stay sharp across the aperture. Use more samples for large apertures. Omit the lens for the pinhole camera. The five control passes ignore the aperture.
* **Light.** `at` is the centre of a one-sided rectangle. `area.target` defines the emitting direction. `size` gives full width and height in metres. An optional non-parallel `up` vector controls roll. Power denotes the far-field intensity on the normal. Increasing size spreads the highlight. Leave `spot` and `radius` out. Shadows and atmospheric light use the sampled position.
* **Finish.** `coat` mixes a second GGX lobe by viewing angle. Both weight and roughness range from zero to one. The surface layer attenuates the base and emission. This uses a single stochastic bounce choice. The layer does not introduce another mesh or a physical film thickness.
* **Pigment.** `detail.deposit` uses seeded, continuous 3D noise in metres. Its own `scale` is in cells per metre. `coverage` controls a soft threshold. Zero disables the deposit, one fills every face. Intermediate values are a bias rather than an exact area percentage. Positive `slope` favours upward surfaces, negative values favour undersides. The deposit changes colour, local roughness and optional bump. Metalness, transmission and coat apply to the entire finish.
* **Display.** Omit `film` to keep the 1.1 response. The optional film preserves neutral mid-grey, eases out of dark tones with `toe`, starts highlight compression at `shoulder` and reduces strong highlight saturation with `bleach`. `saturation` ranges from zero to two. The [JSON schema](schema/look-v1.schema.json) lists numeric ranges.
* **Outliers.** `direct_limit` caps each lamp's contribution before accumulation. `indirect_limit` limits reflected lighting contributions. Both default to zero, which disables them. Lower limits reduce bright speckles at the cost of lost energy. Neither is an exposure control.

For styled glTF files, [KHR_materials_clearcoat](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_clearcoat/README.md) carries the coat parameters. Area lights export as point lights at their centres in the styled scene. Preserve the look to reproduce their extent, lens blur, procedural deposits, film response, air and filters.

## Water and indirect light in 1.3

The [watermill guide](water.md) covers moving water, height fog, a spotlight mask and grazing highlights on organic surfaces. CPU and Vulkan share the camera, wave phases and stratified sample table. Use `sampling: "stratified"` for short beauty renders. The default is `halton`. Extra paths in `indirect.paths` share the first hit and its shadows. Increasing that setting helps noise in indirect light. It cannot resolve a blurred silhouette.

The optional [caustics pass](water.md#trace-light-through-water-and-glass) traces light paths on the CPU, using the same materials, wave phase and scene as the camera. Vulkan gathers the results at the surfaces hit by its own rays. Check `renderer.caustics` for the CPU prepass, path counts, memory used by the map and any crowded cells. Without this option, a single-mesh GPU render still skips the CPU acceleration structure.

## Precision and work limits

Both paths use the same sequence of camera samples, scene coordinates, material data, six output passes and CPU finishing steps. Vulkan uses single precision and the driver's intersection rules. Thin surfaces, coplanar faces, nearly grazing rays or tiny details far from the origin may diverge. Use the CPU for a reference measurement. Byte-identical files across vendors are not a guarantee.

Each distinct mesh gets one acceleration structure. A top-level structure stores placements. The integrator runs strips of at most 131,072 pixels with bounded batches of samples. The GPU path currently accepts at most 2,097,152 stored triangles and limits each storage buffer to the requested device limits. This counts stored geometry before instancing. The host frame for denoising still scales with resolution.

All paths keep the limits on [pixels and primary rays](../skills/theo/references/bilder.md). The conservative lighting budget is 3,221,225,472 queries for `cpu` and `auto` and 25,769,803,776 for explicit `gpu`. An image at 3840 × 2160 with 32 samples uses 265,420,800 primary rays. For each primary ray, allow `(1 + bounces × indirect.paths) × (number of lights + 1)` queries, plus `steps` for each volumetric light in active fog. Studio occlusion can use one more query at zero bounces. The job still has to fit the lighting budget. Invalid geometry and invalid settings are checked before backend selection.

## Repeat the checks

```sh
cargo test --workspace --locked
cargo test --workspace --locked --no-default-features
cargo test -p theo-render --features gpu --locked hardware_ -- --ignored --nocapture
```

The first command validates the WGSL without needing an adapter. The last command requires a real ray-query device. It compares all six passes, glass, transformed instances, strip boundaries and repeat renders against the CPU path. Use [the measurement notes](results.md) to interpret any timings.
