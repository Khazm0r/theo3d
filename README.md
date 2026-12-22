# Theo3D 1.3.5

**Local library edition.** Start with [sharing models](docs/library.md) and the [terrace example](examples/library/terrace.ths). Check `check.library` and `check.brief` with `python tools/theo.py info --check`. Earlier 1.3.5 builds lack these commands. Model packs are plain text. Load them explicitly instead of pasting geometry into the conversation.

```sh
python tools/theo.py library list examples/library/sun.thlib --details
python tools/theo.py script examples/library/terrace.ths --library sun=examples/library/sun.thlib -o terrace-check --review --brief --focus Dial
```

**[Patch notes in German](docs/patchnotes-1.3.5.md) · [What's new in English](CHANGELOG.md#135) · [For Codex and Claude](AGENTS.md)**

**Using Codex or Claude?** Run `python tools/theo.py doctor -o calibration` from this checkout. See the [area guide](docs/areas.md), [seven-line courtyard](examples/script/court.ths) and [two-machine checklist in German](docs/abgleich.md). Compare source identifiers as well as version numbers.

**Building an area with an agent?** Start with [TheoScript for 1.3.5](docs/theoscript.md) and [runnable examples](examples/script). Run `theo info --check`, `theo spec script` and `theo script examples/script/allee.ths --check`. The [agent entry point](AGENTS.md) works with a fresh checkout.

**New in 1.3.5** · [Roots and water](examples/script/brook.ths) · [PBR and lighting](docs/nature.md) · [Lossless GLB compression](docs/meshopt.md) · [Local agents](tools/mcp/README.md). Check `check.nature` and `check.meshopt` and run `theo spec nature`.

[Deutsch](README.de.md) · [CLI reference](docs/cli.md) · [GPU rendering](docs/gpu.md) · [Examples](examples) · [Results](docs/results.md) · [Changelog](CHANGELOG.md) · [MIT](LICENSE)

Theo3D turns short programs and JSON into checked 3D models. You can cut holes, build assemblies, assign materials, render images and place thousands of copies of a shared model. It runs locally, supports CPU and Vulkan GPU rendering and prints results that scripts and agents can read.

![A wooden waterwheel in an autumn forest, with a cascade and light filtering through the trees](docs/atelier/brook.png)

Theo rendered the [watermill](examples/world/brook.json) in Vulkan at 1,600 × 900 with 96 samples per pixel. The stream, spray, roots, moss and sunbeams use [native materials and lights](docs/water.md). All 1,599 placements share 21 meshes.

## First model

Build the **1.3.5 source release** with Cargo, Rust 1.85 or newer and a native linker. The first build needs the dependencies in `Cargo.lock`. Run from this directory in PowerShell or a POSIX shell.

```sh
cargo install --locked --path .
theo info --check
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb
```

The self-test writes no files. The next command drills a hole through a block and prints `1` for its genus. Open `wheel.png` to see the wheel from above or import `gears.glb` into your 3D tool. To run without installing, use `cargo build --release --locked` and replace `theo` with `target/release/theo` or `.\target\release\theo.exe` on Windows.

## Sculpt and bake a game model

Run `theo sculpt -f examples/sculpt/fern-high.json -o fern.html` and open the file in a browser. Edit the relief with eight brushes or change its strokes directly in JSON. The [sculpting guide](docs/sculpt.md) walks through projecting the 81,920-triangle sculpture onto a 1,280-triangle mesh. Both native renderers can preview the result. The exported GLB contains the tangent-space normal map.

## Render the watermill

Use a fresh output directory. The supplied [look](examples/world/brook-light.json) starts at 640 × 360 with eight samples per pixel.

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Open `mill/world.png` and import `mill/world.glb` in a 3D viewer. Change `time` from `0.25` to `1.5` in a copy of the look and render to another folder to move the water and mist. [See how the example works](docs/water.md).

## Trace sunlight through water

A [compass](examples/sun-compass.json) sits beneath a rippling surface. The [look](examples/looks/sun-compass.json) enables `caustics` to trace sunlight through the waves. Watch the bright lines cross the dial and the stone beneath it.

```sh
theo -f examples/sun-compass.json --look examples/looks/sun-compass.json --device auto --stats -o compass.png
```

For a comparison, remove only `caustics` in a copy of the look and choose another output filename. The camera rays still bend. [See how the light paths work](docs/water.md#trace-light-through-water-and-glass).

## Try the GPU renderer

Use `theo info --devices --check` to test camera rays against an instanced scene. The [dusk look](examples/looks/tide-lantern-dusk.json) combines rectangular light sources, a thin lens, weathered surfaces and clearcoat.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png
```

Read `image.renderer.device` in the result. `auto` uses the GPU when possible and reports a CPU fallback. Request `--device gpu` to require Vulkan ray queries. A job without a device setting uses the CPU. The [rendering guide](docs/gpu.md) covers adapter selection, precision, memory limits and building without GPU support.

<img src="docs/atelier/tide-lantern-dusk.png" alt="The weathered lantern at dusk with warm light on the metal and a blue rim highlight" width="370">

## Light the tide lantern

In 1.1, three [profile shapes](docs/profiles.md) build curved handles, hollow glass and turned metal. The [lantern](examples/tide-lantern.json) combines 153 parts. Its [look](examples/looks/tide-lantern.json) sets up glass transmission, patina and a visible beam. Try a small preview first.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png
```

<img src="docs/atelier/tide-lantern.png" alt="A bronze lantern with a turquoise canopy and a glowing flame on a slate base, rendered in Theo3D" width="370">

## Build assets

Use a fresh output directory for each command. A standalone output file such as `wheel.png` can replace an older file of the same name.

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 --distances 8,25 --godot -o cart
theo generate examples/generate/house.json -o house --preview
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats
```

| Open | What to look for |
| --- | --- |
| `cart/asset.json` | A [106-part handcart](examples/handwagen.theo) at 7,524, 5,000 and 2,000 triangles, checked from four directions. The three GLBs keep the parts separate. [Detail levels](docs/game.md) · [UVs and texture sizes](docs/surfaces.md) |
| `house/model.json` | An editable model with a separate material file and connection data. Change the [recipe](examples/generate/house.json), or edit the generated parts. [Vegetation, terrain and building modules](docs/generate.md) |
| `village/world.png` | The complete scene. Compare `view.png` at the same camera. Open `world.glb` in a glTF viewer or copy the directory into a Godot 4 project and instantiate `world.tscn` after import. [Shared models](docs/world.md) |

Use `--max-tris` for a hard limit on modelling work and `game --lod` for automatic simplification. Check the exit code and quality report. A target that cannot be met returns 4. A box collider can cover a doorway. Inspect clearances and choose dedicated collision geometry where it matters.

## Let an agent correct a model

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png
```

An existing [locomotive program](examples/agent/werkstatt.theo) has a set of [measurable goals and allowed edits](examples/agent/lok.json). Theo tries parameter changes, rejects regressions and writes the corrected program. The search runs without a language model. The GLB and PNG commands use that corrected source. Read the [agent guide](docs/agent.md) for checkpoints, budgets and incomplete results.

## Where to go next

* Use `theo spec` to learn the compact language. `theo -i` accepts successive edits and queries. See the [command line contract](docs/cli.md) for exit codes, resource limits and six editor schemas.
* Model in metres with Z up. Export GLB, glTF, OBJ or binary STL. Render PNGs of the lit scene, base colour, normals, depth, part IDs or silhouettes. The [astronomical clock](examples/himmelsuhr.theo) combines 239 parts and [nine materials](examples/looks/himmelsuhr.json).
* Integrate the CLI directly, use the [local MCP adapter](tools/mcp) or follow the [modelling skill](skills/theo/SKILL.md). The adapter and inspection tools are optional.

![An astronomical clock rendered with Theo3D](docs/bilder04/himmelsuhr.png)

Theo3D 1.3.5 builds static geometry and renders one image at a given time. External scripts can vary the camera, placements and material time for a sequence. A graphical scene editor, rigging, fluid solvers and reading Blender projects remain outside its scope. Each shell is checked individually. A successful export alone cannot establish that an assembly fits together or is safe to manufacture.

## Verification and licensing

```sh
cargo test --workspace --locked
cargo test --workspace --locked --release
```

The Rust tests work without external 3D software. See [Contributing](CONTRIBUTING.md) for optional import, schema and documentation checks. The [measurement tool](tools/measure) has a separate lockfile and needs Rust 1.95 or newer. [Measurements and limitations](docs/results.md) include cases where Blender performs better. Many in-depth engineering notes are in German.

Theo3D is available under the [MIT license](LICENSE). Dependencies retain their [own licenses](docs/abhaengigkeiten.md).
