# A tour of the examples

Longer examples for single models, rendering, water, light and automatic correction. Install Theo as described in the [README](../README.md#install) and run the commands from the project folder. Use a new output folder each time.

## Sculpt and bake a game model

Run `theo sculpt -f examples/sculpt/fern-high.json -o fern.html` and open the file in a browser. Edit the relief with eight brushes or change its strokes directly in JSON. The [sculpting guide](sculpt.md) walks through projecting the 81,920-triangle sculpture onto a 1,280-triangle mesh. Both native renderers can preview the result. The exported GLB contains the tangent-space normal map.

## Render the watermill

Use a fresh output directory. The supplied [look](../examples/world/brook-light.json) starts at 640 × 360 with eight samples per pixel.

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Open `mill/world.png` and import `mill/world.glb` in a 3D viewer. Change `time` from `0.25` to `1.5` in a copy of the look and render to another folder to move the water and mist. [See how the example works](water.md).

## Trace sunlight through water

A [compass](../examples/sun-compass.json) sits beneath a rippling surface. The [look](../examples/looks/sun-compass.json) enables `caustics` to trace sunlight through the waves. Watch the bright lines cross the dial and the stone beneath it.

```sh
theo -f examples/sun-compass.json --look examples/looks/sun-compass.json --device auto --stats -o compass.png
```

For a comparison, remove only `caustics` in a copy of the look and choose another output filename. The camera rays still bend. [See how the light paths work](water.md#trace-light-through-water-and-glass).

## Try the GPU renderer

Use `theo info --devices --check` to test camera rays against an instanced scene. The [dusk look](../examples/looks/tide-lantern-dusk.json) combines rectangular light sources, a thin lens, weathered surfaces and clearcoat.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png
```

Read `image.renderer.device` in the result. `auto` uses the GPU when possible and reports a CPU fallback. Request `--device gpu` to require Vulkan ray queries. A job without a device setting uses the CPU for short pictures and `auto` for long ones. The [rendering guide](gpu.md) covers adapter selection, precision, memory limits and building without GPU support.

<img src="atelier/tide-lantern-dusk.png" alt="The weathered lantern at dusk with warm light on the metal and a blue rim highlight" width="370">

## Light the tide lantern

Three [profile shapes](profiles.md) build curved handles, hollow glass and turned metal. The [lantern](../examples/tide-lantern.json) combines 153 parts. Its [look](../examples/looks/tide-lantern.json) sets up glass transmission, patina and a visible beam. Try a small preview first.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png
```

<img src="atelier/tide-lantern.png" alt="A bronze lantern with a turquoise canopy and a glowing flame on a slate base, rendered in Theo3D" width="370">

## Let an agent correct a model

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png
```

An existing [locomotive program](../examples/agent/werkstatt.theo) has a set of [measurable goals and allowed edits](../examples/agent/lok.json). Theo tries parameter changes, rejects regressions and writes the corrected program. The search runs without a language model. The GLB and PNG commands use that corrected source. Read the [agent guide](agent.md) for checkpoints, budgets and incomplete results.

![An astronomical clock rendered with Theo3D](bilder04/himmelsuhr.png)

The [astronomical clock](../examples/himmelsuhr.theo) combines 239 parts and [nine materials](../examples/looks/himmelsuhr.json).
