# Theo3D

**Local 3D modeling for scripts and AI agents.** Describe a part, check its geometry, render a preview, or export a mesh. Theo3D runs on the CPU and returns structured JSON. Once built, the `theo` command runs offline without a GPU, Blender, Python, or an AI service.

[Deutsch](README.de.md) · [Examples](examples) · [Command reference](src/spec.txt) · [Agent guide](docs/agent.md) · [Measurements](docs/results.md) · [MIT license](LICENSE)

| Starting model | After five accepted edits |
| --- | --- |
| ![Toy locomotive with a short boiler and wheels above the rails](docs/bilder05/vorher.png) | ![Toy locomotive with all six wheels on the rails](docs/bilder05/lok.png) |

These are CPU renders of the same [239-part locomotive](examples/agent/werkstatt.theo). A [job file](examples/agent/lok.json) permits changes to five numbers. Theo checks ten requirements, including wheel contact, axle spacing and the visible height of the smokestack. It keeps an edit only when the model improves without moving another target further out of range.

## Scenes from shared models

![A small village with timber houses and a two-axle cart, rendered by Theo on the CPU](docs/atelier/hamlet.png)

```sh
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot
```

Version 0.9 adds [instanced scenes](docs/world.md) and a native renderer for them. The [village](examples/world/hamlet.json) has 779 placements and 890,400 full-detail triangles. Its 3.22 MB GLB stores 45,472 triangles. The camera snapshot selects fewer objects but uses several detail levels at once, so its file is larger. See the [measurements for three scenes](benchmarks/v09-pc/worlds.json), including a forest of 50,000 trees.

## Seeded models

```sh
theo generate examples/generate/house.json -o house --preview
theo game --recipe examples/generate/pine.json --lod 800,480 --godot -o fir
```

Version 0.8 adds [editable tree, rock, grass, terrain and building recipes](docs/generate.md). The [terrain checks](benchmarks/v08-pc/tiles.json) compare all shared edges of 64 tiles after binary export. The game route can also export height-field collision and a clear passage through a modular gate.

## Game assets

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --lod 5000,2000 --distances 8,25 --godot -o cart
```

The [game export guide](docs/game.md) covers the GLBs, box collisions, optional Godot 4 scene and the checks on all 106 parts. See the [Blender comparison](benchmarks/v06-pc/decimate.json) for the measured limits of the method.

Version 0.7 adds [UV charts and texture resizing](docs/surfaces.md). With `--texture-size 128` the full cart uses 415 KB, down from 896 KB. Its area-weighted colour error is 0.79% of the sRGB range at triangle centroids after [re-import in Blender](benchmarks/v07-pc/blender.json). Use `--atlas 512` for a single paintable base-colour map and tangent frames.

## Try it

Build from this checkout with Rust 1.85 or newer, Cargo and your platform's native linker. The first build needs access to the locked dependencies. The crate is named `theo3d` and the executable is `theo`.

```sh
cargo install --path . --locked
theo --version
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
```

The third command drills through a block and reports `1` for its genus. The last renders a brass wheel from above. Single quotes work in PowerShell and POSIX shells. To skip installation, run `cargo build --release --locked` and use `target/release/theo` or `.\target\release\theo.exe` on Windows.

### Reproduce the locomotive

Run these commands from the repository root. Rendering the high-sample preview takes longer than solving the job.

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png
```

The first command writes an editable model. The GLB contains the geometry, seven materials, lighting and a camera. The PNG is a separate preview. See [specific goals, rejected edits and checkpoints](docs/agent.md) for a smaller example.

## What you can build

- Combine solids with unions, intersections and cuts. Name individual parts, reuse definitions and repeat or mirror placements. Dimensions default to metres. The vertical axis is Z.
- Inspect triangle counts, bounds, surface area, volume and topology. Use `--max-tris` to enforce a triangle budget before generation.
- Export GLB, glTF, OBJ or binary STL. Render PNGs of the scene, base colors, normals, depth, part IDs and silhouettes.
- Use `theo -i` to keep a process running. Submit models one line at a time, inspect the last valid result and try a targeted edit. For tool integration there is an optional [local MCP adapter](tools/mcp) and a [modeling skill](skills/theo/SKILL.md).
- Correct a supplied parametric model against numerical and multi-view goals. An external agent can design the model or write the job. The built-in search has no language model and accepts only explicitly editable parameters.

```sh
theo spec wheel ops
theo spec agent goals budget
theo -f examples/handwagen.theo --max-tris 8000 -o cart.glb
theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json -o clock.glb
```

![Astronomical clock with brass rings, dial and planets rendered by Theo3D](docs/bilder04/himmelsuhr.png)

The [astronomical clock](examples/himmelsuhr.theo) contains 99,600 triangles. The assemblies here are static examples. A valid mesh is only one part of checking an assembly. Allow for clearances, intended contacts and loads before manufacturing anything.

## Tests and measurements

```sh
cargo test --workspace --locked
cargo test --workspace --locked --release
```

The core test suite runs without external 3D tools. The [measurement tool](tools/measure) uses a separate lockfile and Rust 1.95 or newer. The optional [glTF check](tools/validate) uses Node.js. Blender is used for independent import checks and timed comparisons.

In an internal test, version 0.5.0 solved 60 of 60 parameter corrections, 42 on the first proposal. It also left 12 correct models unchanged and stopped as expected on 24 constrained jobs. The test families were known and the sampled parameters were held back. [Results and limits](docs/results.md) include all trials, hardware details, a two-script Blender comparison and examples where parallel execution provides little benefit.

## Project notes

- The CLI and JSON keys are in English. Detailed [language](skills/theo/references/v3.md), [rendering](skills/theo/references/bilder.md), [architecture](docs/architektur.md) and [roadmap](docs/roadmap.md) documents are currently in German.
- This is a source release. Build, run and test locally. No installer or public package registry is required.
- Theo3D is available under the [MIT license](LICENSE). Dependencies retain their respective [licenses](docs/abhaengigkeiten.md).
