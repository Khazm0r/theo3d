# Theo3D

[Deutsch](README.de.md) · [CLI reference](docs/cli.md) · [GPU rendering](docs/gpu.md) · [Examples](examples) · [Results](docs/results.md) · [Changelog](CHANGELOG.md) · [MIT](LICENSE)

Theo3D turns short programs and JSON into checked 3D models. You can cut holes, build assemblies, assign materials, render images and place thousands of copies of a shared model. It runs locally, supports CPU and Vulkan GPU rendering and prints results that scripts and agents can read.

![A morning view of a hillside village with timber houses and a handcart, rendered in Theo3D](docs/atelier/hamlet.png)

The [village](examples/world/hamlet.json) has 779 placements. Its full scene represents 890,400 triangles with 45,472 stored in the shared meshes. Theo rendered this image with its own [CPU renderer](docs/render.md). The [scene guide](docs/world.md) includes the camera and sampling settings.

## First model

Build the **1.2.0 source release** with Cargo, Rust 1.85 or newer and a native linker. The first build needs the dependencies in `Cargo.lock`. Run from this directory in PowerShell or a POSIX shell.

```sh
cargo install --locked --path .
theo info --check
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb
```

The self-test writes no files. The next command drills a hole through a block and prints `1` for its genus. Open `wheel.png` to see the wheel from above or import `gears.glb` into your 3D tool. To run without installing, use `cargo build --release --locked` and replace `theo` with `target/release/theo` or `.\target\release\theo.exe` on Windows.

## Try the GPU renderer

Use `theo info --devices --check` to test camera rays against an instanced scene. The new [dusk look](examples/looks/tide-lantern-dusk.json) combines rectangular light sources, a thin lens, weathered surfaces and clearcoat.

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

Theo3D 1.2 focuses on static geometry and images. It has no interactive editor, sculpting, rigging, animation or simulation. It does not read Blender project files. Each shell is checked individually. A successful export alone cannot establish that an assembly fits together or is safe to manufacture.

## Verification and licensing

```sh
cargo test --workspace --locked
cargo test --workspace --locked --release
```

The Rust tests work without external 3D software. See [Contributing](CONTRIBUTING.md) for optional import, schema and documentation checks. The [measurement tool](tools/measure) has a separate lockfile and needs Rust 1.95 or newer. [Measurements and limitations](docs/results.md) include cases where Blender performs better. Many in-depth engineering notes are in German.

Theo3D is available under the [MIT license](LICENSE). Dependencies retain their [own licenses](docs/abhaengigkeiten.md).
