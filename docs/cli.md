# Theo3D 1.5.0 command line

For a complete area use [TheoScript](theoscript.md). Run `theo script examples/script/grove.ths --check` and `theo spec script` for the short reference.

Theo builds **static solids, triangle meshes, images and instanced scenes**. It accepts a program or a job, writes local files when requested and reports measurements. You can run it on a machine without a display. No account, Blender installation or running model server is required.

## Try it

Run from the root of a source checkout after `cargo install --locked --path .`. Pick fresh names for output directories. Both PowerShell and a POSIX shell accept the single quotes here.

```sh
theo info --check
theo 'p.6 .35 .1 32' -m t
theo 'p.6 .35 .1 32' -v iso:beauty:384:8 -p brass -o ring.png
theo -f examples/lochplatte.theo --plan
theo -f examples/lochplatte.json -s -o plate.glb
theo agent examples/agent/abstand.json --source
theo generate examples/generate/house.json -o house --preview
theo game -f house/model.json --look house/look.json --godot -o house-asset
theo world examples/world/forest.json -o grove --godot
```

The second command counts the triangles of a pipe with outer radius 0.6 m, inner radius 0.35 m, height 0.1 m and 32 segments. It prints `256`. The next command renders it. The two plate examples show the editable program and the equivalent graph. The agent moves the box centres to −16 and +16 mm for a 30 mm gap. The house remains editable as JSON. Its exported scene is `house-asset/asset.tscn`. A single shared model can also be placed many times, as in `grove/world.glb`.

## Process and compatibility

* `theo --version` identifies the executable. `theo info` emits a JSON object with `kind` equal to `info`, `v` equal to `1`, the release in `theo`, supported formats, exit codes and limits. `--check` performs a small in-memory construction, mesh, render, instancing and correction test. Check both exit status and `check.ok`. Add `--devices` to enumerate Vulkan adapters and compare an automatic image with a CPU mask. Check `check.renderer.device` to tell which device ran.
* In the 1.x line, rely on documented flag names, units, exit codes, job versions and the meaning of documented report fields. Accept additional output fields. Reject unknown input versions. Keep the executable version alongside saved work when identical bytes matter. CLI help, messages, timings, image hashes and internal Rust APIs can change. The library crates are implementation details.
* Provide one UTF-8 program as an argument, via `-f FILE` or on stdin. `-f -` explicitly selects stdin. Inputs can be compact text, typed v3 source, JSON v1 or JSON v3. `theo spec` lists language defaults. Read `theo spec fn ops` for shapes and transforms. `--plan` checks types, dependencies and static limits without constructing the final mesh. Run the model to verify actual geometry.
* Distances are metres unless a program specifies units. Angles default to degrees. Z points up. OBJ and STL keep these coordinates. For GLB, glTF and Godot the conversion is `(x, y, z) → (x, z, −y)`. Triangle metrics count geometric faces before material and UV vertex splits. STL has no standard unit tag.
* Each modelling request produces one line on stdout. Parse JSON, including scalar values from `-m`. `spec`, help and version produce text. A normal successful build returns `{"ok":true}`. `-s` adds measurements or error detail. A data error carries `err` and can include `path`, `need`, `part` and location. `at` is a zero-based byte offset for source diagnostics. Line and column numbers start at 1. Use the code and fields for automation.
* During `theo -i` send one request per line and read one response per line. A literal edit such as `^b2=>b3` changes one unambiguous occurrence in the draft. A query such as `?t` reads the last valid result. A failed build can leave an invalid draft. The last response determines the exit status at EOF. Check every response in a session. The [process reference](../skills/theo/references/protokoll.md) covers the edit and diagnostic details.

| Code | Meaning | Caller action |
| --- | --- | --- |
| 0 | Success | Read the result or requested measurements. |
| 2 | Invalid request, limit, geometry or precision | Inspect the diagnostic and fix the input. |
| 3 | I/O failure | Check the path, its parent, access and free space. |
| 4 | An explicit target remains unmet or the agent paused | Inspect the report and retain an intermediate result only if desired. |

File output via `-o name.ext` selects the format by extension. A successful write can **replace an existing file**. Use a different path from your input. The parent must exist. Multi-file exports require an unused directory name and stage the content beside it. Leave sibling files together. Avoid concurrent writers to the same destination.

## Command map

| Invocation | Contract |
| --- | --- |
| `theo PROGRAM -s` | Check shells, topology, measurements and bounds. `--max-tris` rejects over-budget input before export. [Geometry](vertrag-0.2b.md) · [v3](../skills/theo/references/v3.md) |
| `theo PROGRAM --look LOOK -o model.glb` | Embed the visual settings. Use PNG for beauty, normal, mask, depth, albedo or ID output. [Camera and material options](../skills/theo/references/bilder.md) |
| `theo agent JOB --trace` | Measure a v3 source and change only named controls. `--check` measures the initial state. `--steps` can pause. `--resume` verifies a checkpoint. Observe `ok`, `valid`, `stop`, `open` and `used`. [Agent](../skills/theo/references/agent.md) |
| `theo generate JOB` | Print a regular v1 model. With `-o DIR` also save its look, source recipe and measurements. [Recipes](generate.md) |
| `theo game -f FILE -o DIR` | Export `asset.json` and `lod0.glb`. Add `--lod` to reduce detail, `--atlas` to bake, `--texture-size` to shrink tiles or `--godot` for a scene. [Assets](game.md) · [Surfaces](surfaces.md) |
| `theo script AREA.ths --check` | Build and validate an area. Use `-o DIR` for files. [TheoScript](theoscript.md) · [Nature and lighting](nature.md) |
| `theo meshopt input.glb -o output.glb` | Pack and verify a Theo GLB. Add `--decode` to restore it. [Layout and compatibility](meshopt.md) |
| `theo world JOB -o DIR` | Export `world.json`, a full-detail GLB and, if anything remains in range, a distance-selected GLB. The optional Godot export includes a reusable mesh library and placement data. [Scenes](world.md) |

Use `--best` with `agent` or `game` to keep a valid intermediate output when a target is missed. Exit 4 still applies. An agent checkpoint or evidence directory may record an unfinished search. A scene requires all its models to pass. Never treat the existence of an older asset as proof of a successful run.

## Render device

Use `--device cpu|auto|gpu` for PNG and for `--preview` with `world`, `game` or `generate`. A device flag overrides the look. Without a flag or a `device` in the look, the CPU draws short pictures, and from about a second of work on `auto` applies: a graphics card with ray queries takes over, or the CPU carries on and names the reason. Name `cpu` when pictures must be the same on every computer. Read `image.renderer` in PNG stats or [inspect the manifest](gpu.md#control-a-job) for previews. A strict GPU failure returns exit code 2 with `err` equal to `device`. Invalid settings are reported separately.

The [studio guide](gpu.md) covers thin-lens perspective, rectangular sources, layered materials and tone mapping. These settings extend the existing look format. Keep the look alongside exported files.

Use `--meshopt` for a GLB, game, world or script export only when the reader understands EXT_meshopt_compression. Godot switches require a separate uncompressed export. Use `theo spec script nature meshopt` for the compact syntax and [local workflow](lokal.md).

## Profiles and light

Version 1.1 adds three solids to model JSON v1. Use `theo spec sweep loft lathe` for minimal examples or follow the [lantern guide](profiles.md). The optional material, atmosphere and light settings use the existing `--look` file. The CLI keeps the 1.x job versions. Earlier executables reject the new fields. `theo info --check` now also builds all three profiles and lights a small image.

Version 1.3 adds [water, sky lighting and organic surfaces](water.md). Run `theo spec image light paint` for JSON snippets. The `time` field uses seconds. The command renders one frame per request. `theo info --check` renders two times in memory and checks that the pixels differ.

## Editor support

Associate the appropriate file with an editor schema using the editor's settings. Keep all six schemas together for relative references. Do not insert `$schema` into a job. Theo reads the job directly and rejects unknown fields.

| Input | Structural schema | Example |
| --- | --- | --- |
| Parts and explicit triangle meshes | [model v1](schema/model-v1.schema.json) | [Tetrahedron](../examples/tetraeder.json) |
| Operation graph with indexed inputs | [model v3](schema/model-v3.schema.json) | [Plate](../examples/lochplatte.json) |
| Camera, lighting and material look | [look](schema/look-v1.schema.json) | [Handcart](../examples/looks/handwagen.json) |
| Goal and edit constraints | [agent v1](schema/agent-v1.schema.json) | [Gap](../examples/agent/abstand.json) |
| Seeded model | [recipe v1](schema/recipe-v1.schema.json) | [House](../examples/generate/house.json) |
| Prototypes, terrain and instances | [world v1](schema/world-v1.schema.json) | [Forest](../examples/world/forest.json) |

These [JSON Schema 2020-12](https://json-schema.org/draft/2020-12/json-schema-validation) files check structure. The look format has no version key. Validation of duplicate keys, numeric spellings, cross-references, ordering, geometric constraints, work limits and actual export precision belongs to the CLI. A schema match alone cannot certify a model.

## Sculpting

Use `theo sculpt -o studio.html` for a standalone brush editor. JSON v1 parts accept strokes and subdivision directly. Run `theo spec sculpt brush bake` for the short contract. The [sculpting guide](sculpt.md) covers the editor, reproducible jobs, projection and import checks. Confirm `check.sculpt` and `check.normal_bake` with `theo info --check` when upgrading from 1.3.0 to 1.3.5.

## Planning resources

* A regular job is limited to 8 MiB of UTF-8, 256 parts and one million vertices and triangles. Extra constraints apply to Boolean operations, v3 graphs and the agent. Each part must pass its own checks. Separate shells in an assembly can overlap.
* The agent accepts up to 16 controls, 32 goals and seven views. Its time budget is checked between evaluations. The event byte limit bounds the trace, excluding the prompt and final answer.
* Limit parallel part construction with `THEO_JOBS` from 1 to 32. Rendering uses `--threads` from 1 to 64. One image has at most 8,192 pixels per side, 16,777,216 pixels overall and 268,435,456 primary rays.
* `theo script FILE` leaves the finished parts of a larger scene for its next start: furnished rooms, far models of houses and the places where `--check` found nothing. Each part is known by everything it depends on, so a result is the same with and without them, byte for byte. There is one file per script in the cache folder of the user, `theo3d` in `%LOCALAPPDATA%`, `~/Library/Caches` or `$XDG_CACHE_HOME` (else `~/.cache`). `THEO_CACHE=DIR` names another folder, `THEO_CACHE=off` keeps nothing. One file takes up to 96 MiB and all of them together up to 384 MiB, then the oldest ones go. Another version of the program, a damaged file or a second program at the same time do no harm, and the folder can be deleted at any time. A script from stdin keeps nothing.
* A world allows at most 4,096 prototypes, 200,000 placements, 4,096 chunks, 65,536 batches and 65,536 colliders. Stored triangles, expanded triangles, memory and work have separate caps. A particular job can hit a different limit first.

The command line covers static modelling, sculpting, normal baking, procedural materials, geometry checks, CPU and Vulkan rendering and export. Animation, rigging, simulation and editing existing Blender project files fall outside the 1.3 contract.
