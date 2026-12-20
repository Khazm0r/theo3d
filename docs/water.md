# Water, indirect light and organic materials

The [watermill](../examples/world/brook.json) is a complete example. A shallow pool covers stone slabs, curved strips form the cascade and separate pieces catch the light as spray. Rough bark, moss and leaves need different responses to the same grazing light. Change the materials in the world file and the camera, lamps and time in the [look](../examples/world/brook-light.json).

![Waterwheel and stream in autumn light](atelier/brook.png)

## Render two moments

Start in the source directory. Use a new destination for each render. A CPU build can run this example. For a strict hardware check, use `--device gpu` and read `full.preview.renderer` in the result. See the [GPU guide](gpu.md) for adapter selection and budgets.

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Open `mill/world.png`. Copy the look, change `time` from 0.25 to 1.5 and use that copy with `-o later`. The wave phases, foam and wisps move in the second image. Both world meshes stay identical. For a sequence at 24 frames per second, set `time` to the start time plus the frame index divided by 24. Keep the seed fixed. Time is in seconds, defaults to zero and accepts −86,400 through 86,400.

The default preview is 640 × 360 at eight samples per pixel. The picture above uses `"size":[1600,900]`, `"samples":96` and `--device gpu`. The [Python source](../tools/measure/brook.py) is optional. Run `python tools/measure/brook.py fresh-scene` to regenerate both inputs.

## Give water a body

This is the `Spring` material in the `Bed` prototype. Use closed geometry for transmission. Separate the water surface from the bed to get a measurable path through the water.

```json
{
  "name": "Spring", "parts": ["Spring_*"],
  "color": "467c83", "roughness": 0.092, "smooth": 48,
  "detail": {
    "pattern": "current", "scale": 2.58, "bump": 0.121,
    "contrast": 0.39, "variation": 0.063, "tint": "b6dbd3",
    "axis": [0, 0, 1],
    "flow": {
      "velocity": [-0.12, -0.77, 0],
      "streaks": 0.53, "foam": 0.263, "color": "e8fbff"
    }
  },
  "coat": {"weight": 0.27, "roughness": 0.11},
  "transmission": {
    "ior": 1.333, "amount": 0.83, "attenuation": "2d6c6d",
    "distance": 0.772, "thickness": 0.42, "scatter": "457984"
  }
}
```

* Set `detail.axis` perpendicular to the main wave plane. Three travelling waves have different speeds. `detail.flow` works only with `current`. Its `velocity` moves the pattern in metres per second along the world axes. Each component accepts −100 through 100 and defaults to zero. A zero velocity still permits wave motion. Keep the shot near its local start time. With very large offsets, single precision loses fine ripples. The GPU skips procedural detail outside ten million pattern cells.
* `streaks` elongates the pattern along the flow. `foam` adds lighter, rougher, less transmissive patches, including in shadows. Both range from 0 to 1 and default to zero. The default foam `color` is `def3f4`. Use a second material with more foam at the foot of a fall.
* `transmission.scatter` defaults to black. It tints an approximation to light scattered along a submerged path. The estimate uses visible illumination at entry and the fraction removed by absorption over the measured distance. This term vanishes in an unlit pool. Allow at least two bounces for a ray to enter and leave a slab. The example uses three.
* These controls shade a surface. They do not simulate fluid dynamics, solve nested media, displace the mesh or create droplets. Model the waterline and spray separately. Static glTF geometry stays static as `time` changes.

## Bring daylight through an opening

Set these fields in the look. The mill uses two secondary paths. A guide is optional and is most useful indoors, where a bright opening occupies a small angle.

```json
{
  "bounces": 3,
  "sampling": "stratified",
  "indirect": {
    "paths": 2,
    "guide": {"target": [1, 0, 5], "radius": 1, "weight": 0.3}
  },
  "sky": {"zenith": "a2cdff", "horizon": "ffedd7", "ground": "6c4938"}
}
```

`sky` colours the environment above and below the horizon. `environment` changes its intensity. Set `background` separately for the visible backdrop. Omitting `sky` preserves the studio environment.

`indirect.paths` accepts 1 through 4 and defaults to 1. Each camera sample shares its first hit and direct lighting. Additional paths average independent continuations of that hit. This spends work on bounced light. Increase camera samples first if the noise is in edges, lens blur or direct shadows. Multiple paths or a guide require `bounces` of at least one.

Aim `guide.target` at a real opening and choose `radius` in metres to cover it. Each target coordinate must be within ±100,000,000 m, radius within 0.00001 to 1,000,000 m and `weight` within 0 to 0.85. Theo mixes directions towards that sphere with material sampling and accounts for both probabilities. Rays still test visibility. A blocked window stays blocked. A guide pointed away from the useful light can increase noise. Very narrow, back-facing or enclosing targets fall back to ordinary sampling.

The default `sampling` is `halton`. Try `stratified` for short beauty renders. It spreads samples across the first 32 lighting dimensions using a shared table on CPU and Vulkan. It keeps the same camera samples and ray budget. Compare several seeds before judging noise. Denoising and light clamps can hide differences or lose fine reflections.

## Shape a shaft of light

Use a lamp with `at`, `spot` and positive `volume`. Set a nonzero `atmosphere.density` and give the atmosphere enough `steps` to resolve shadows. The mask in this excerpt from the mill breaks a broad spot into bands.

```json
{
  "target": [-0.573, -0.259, 0.09], "inner": 5.28, "outer": 21.794,
  "seed": 335, "breakup": 0.93,
  "gobo": {"scale": [2.409, 0.34], "rotate": 74, "cutoff": 0.086, "softness": 0.544}
}
```

Use this object inside `lights[].spot`. `breakup` controls how strongly the mask modulates light on surfaces and in air. The mask has no effect at zero breakup. Each `scale` axis accepts 0.05 to 16, `rotate` accepts ±360 degrees, `cutoff` accepts −1 to 1 and `softness` accepts 0.02 to 2. Defaults are `[1,1]`, 0, 0 and 1 respectively.

Add `mist` inside `atmosphere`. Heights and velocities use world coordinates with Z up.

| Field | Default | Effect |
| --- | --- | --- |
| `height` | 0 | Base elevation in metres, within ±2,000,000 |
| `falloff` | 0 | Exponential density loss above the base, 0 to 20 per metre |
| `strength` | 0 | Wisp contrast in the scattered light, 0 to 1 |
| `scale` | 0.6 | Wisp frequency, 0.0001 to 1,000 cells per metre |
| `drift` | `[0,0,0]` | Wisp velocity, each component within ±100 m/s |
| `seed` | 0 | Unsigned 32-bit pattern seed |
| `halo` | 0 | Mix in a broad, isotropic scattering term, 0 to 1 |

The renderer integrates height-dependent extinction along straight segments. Wisps modulate how much light scatters towards the viewer. Extinction stays smooth. This is a single-scattering approximation. Dense fog with many bright lamps may need a lower exposure or a smaller `volume`.

## Build a soft or fibrous surface

Use `detail.pattern` of `root` for long twisted bark fibres, `moss` for tufted clumps and `foliage` for veins. Start with low `bump` and align the axis with the main fibres. `detail.grain` introduces smaller pores and fissures on any pattern. It defaults to zero and accepts 0 through 1. For a surface seen at a distance, reduce grain before raising the sample count.

```json
{
  "name": "Moss", "parts": ["Moss_*"], "color": "4e5726",
  "roughness": 0.92, "smooth": 48, "sheen": "929333",
  "detail": {
    "pattern": "moss", "scale": 9.34, "bump": 0.276,
    "contrast": 0.51, "grain": 0.64, "variation": 0.124, "tint": "a99c42"
  }
}
```

`sheen` adds a broad grazing reflection and reduces the base lobe by the strongest sheen channel. It defaults to black. Styled glTF exports carry this colour and a fixed roughness of about 0.707 through `KHR_materials_sheen`. Viewer support varies. Keep both JSON files for procedural details, lighting, the in-water scattering approximation, animated patterns and the native film response.

[Look schema](schema/look-v1.schema.json) · [CPU and Vulkan checks](../tools/measure/check_v13_render.py) · [Measurements](results.md)
