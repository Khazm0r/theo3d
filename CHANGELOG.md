# Theo3D changes

This file follows the command line and file formats. Earlier measurements and design decisions remain in [the project history](docs/roadmap.md).

## 1.3.0

* Added [currents and sunlight](docs/water.md) to CPU and Vulkan rendering. Flow in metres per second drives waves and foam. A lit entry point and the distance inside a medium determine the in-scattered colour.
* Added stratified sampling, up to four paths from one primary hit, an optional aperture guide and a three-colour environment. Existing looks keep their previous sampling sequence.
* Added height-dependent mist, drifting illumination, spot patterns, roots, moss, foliage, fine grain and glTF sheen. The [watermill](examples/world/brook.json) demonstrates the new controls.
* Split large eligible scene libraries into bounded parallel batches while preserving mesh order, budgets and diagnostics. Added a flow test to `info --check` and extended the [look schema](docs/schema/look-v1.schema.json).
* The CLI reads older 1.x jobs. Older binaries reject new fields. Native look parameters stay with the source files. A GLB carries static geometry and supported material extensions.

## 1.2.0

* Added [native Vulkan rendering](docs/gpu.md) for all six PNG passes, shared mesh instances and `game`, `world` and `generate` previews. `--device gpu` requires hardware ray queries. `--device auto` reports a fallback. The default stays on the CPU.
* Added `info --devices`, a rendered mask comparison with `--check` and per-image device diagnostics. The default Cargo build includes GPU support. Use `--no-default-features` for CPU-only builds.
* Added thin-lens focus, rectangular area lights, a second GGX lobe for clearcoat, slope-dependent pigment, an optional film response and per-light highlight limits to both renderers. The [dusk lantern](examples/looks/tide-lantern-dusk.json) exercises these options.
* Styled glTF and game exports carry optional `KHR_materials_clearcoat` data. The JSON job versions remain unchanged. Older parsers reject new fields.
* Added a [paired token check](tools/measure/check_v12_tokens.py) that reimports the actual GLB files before reporting counts.

## 1.1.0

* Added [sweep, loft and lathe](docs/profiles.md) to model JSON v1, including preflight counts and ordinary topology checks. The compact language and v3 graph retain their existing formats.
* Added five procedural surface patterns, emission, dielectric paths with absorption and coloured shadows, soft local light sources, spotlights, distance limits, single scattering, contrast and optional bloom. The [tide lantern](examples/tide-lantern.json) is a complete example.
* Added glTF material extensions for transmission, volume, index of refraction and strong emitters. Native surface detail and atmospheric effects remain in the look file.
* Parallelised bounded world prototype builds. Reused an identical full layout for both snapshots while keeping the files independent. Preserved distinct culling and low-detail previews.
* Extended `info --check`, CLI help, editor schemas and integration checks. See the [local results](docs/results.md).

## 1.0.0

* Established the [1.x process contract](docs/cli.md) with stable command meanings, versioned job formats and status codes. `theo info` prints capabilities and limits. `theo info --check` exercises the installed executable entirely in memory.
* Added [editor schemas](docs/schema) for JSON models v1 and v3, material looks, recipes, scenes and agent jobs. Added isolated execution tests for the documentation and a second check of the shipped JSON examples.
* Hardened the recipe and scene readers. Objects with named fields are required where the format calls for objects. Positional arrays that were inadvertently accepted in those positions in 0.8 or 0.9 must be converted to objects. Vectors, node tuples and lists keep their documented array syntax. Large collections are checked during parsing.
* Verified the existing model, material, image, session, correction and MCP paths along with the new exports. See the [local release report](docs/ergebnisse-1.0.md) for measurements and platform coverage.

### Upgrading from 0.5

Rebuild with `cargo install --locked --path .`. If a previous executable is still on your PATH, check `theo --version` and run `theo info --check`. Existing compact, v3 and JSON v1/v3 model inputs still work. Keep using `--max-tris` for hard limits. Opt into reductions with `game --lod`. Give each directory export a fresh name. The separate MCP adapter still provides the scoped correction tools documented in [its guide](tools/mcp/README.md).

## 0.9.0

Added [scenes](docs/world.md) with prototypes, deterministic placement, terrain snapping, spatial chunks, shared GLB meshes, distance-selected views, CPU rendering of instances and optional Godot 4 MultiMesh export. Added scale tests up to 50,000 placements.

## 0.8.0

Added [editable recipes](docs/generate.md) for plants, rocks, tiled terrain and modular buildings. A seed reproduces the variation. The regular JSON model and its look can be edited independently. Terrain edges can be locked during simplification.

## 0.7.0

Added [surface tools](docs/surfaces.md). The exporter can shrink repeated textures or bake a base-colour atlas with UV charts, padding and tangent frames. It measures coverage, colour error and storage per level.

## 0.6.0

Added [asset export](docs/game.md) with bounded geometry simplification, part protection, reuse of identical meshes, four-view silhouette checks, per-part volume checks, simple collision boxes and optional Godot 4 scenes.

## 0.5.0

Added [local constrained corrections](skills/theo/references/agent.md), replayable checkpoints, measurement traces, evidence directories and optional MCP integration. The [earlier milestones](docs/roadmap.md) cover the solid kernel, compact language, v3 expressions and CPU rendering.
