# Curves, sections and light

The [tide lantern](../examples/tide-lantern.json) is a working example of all three profile shapes. Theo builds the lifting handle along a curve, joins successive glass sections into a hollow wall and turns the metal canopy around the vertical axis. The [look](../examples/looks/tide-lantern.json) adds oxidised metal, a walnut grip, an emissive flame and a cool shaft of light.

<img src="atelier/tide-lantern.png" alt="A bronze lantern with a turquoise cap, a glass body and a carved handle on polished slate" width="460">

## Render and export

From a source checkout with the CLI installed, start with a small preview. Omit the size and sample overrides for the full 1,080 × 1,200 image at 48 samples per pixel. The final two commands write a studio GLB and a separate asset without studio lighting. Use a fresh directory for the asset.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json -o lantern.glb
theo game -f examples/tide-lantern.json --look examples/looks/tide-lantern.json -o lantern-asset
```

Try these edits on a copy.

* Increase the radii in `Handle.shape.sweep.path` to thicken the metal bow. Each record ends with the local radius.
* Change the `Crystal` glass material named `SeaGlass` to `"ior":1` to remove optical bending. Leave the geometry untouched and compare the flame.
* Set `volume` to zero on the spotlight to remove its beam while keeping the light on the metal. Set the look's `bloom.strength` to zero to isolate the direct highlight.
* Render the `normal` and `albedo` passes to inspect shading features. `mask`, `depth` and `id` still measure the first physical surface, including glass.

## Model v1

The [JSON schema](schema/model-v1.schema.json) checks record structure. The CLI checks sizes, neighbouring controls, winding, closed topology and intersections within each part. Keep profile inputs in v1. The v3 primitive graph has no equivalent operation. Place a complete model under `model` in a [world prototype](world.md) or pass it to the standard and [game](game.md) commands. Coordinates are metres, Z is up.

```json
{
  "v": 1,
  "parts": [
    {"id":"handle","shape":{"sweep":{"path":[[0,0,0,0.2],[0,0.1,1,0.18],[0,0,2,0.141]],"segments":8,"steps":2,"twist":17,"phase":0.7,"fluting":0.08,"limit_bends":true}},"ops":[{"move":[2,0,0]}]},
    {"id":"base","shape":{"loft":{"rings":[[[-1,-1,0],[1,-1,0],[1,1,0],[-1,1,0]],[[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]]],"caps":"strip"}}},
    {"id":"rim","shape":{"lathe":{"section":[[0.55,1],[0.75,1],[0.75,1.3],[0.55,1.3]],"segments":8}}}
  ]
}
```

The sample above has 152 triangles. All three profiles accept the usual part operations. Profile counts enter `--max-tris` before tessellation. As elsewhere, assembly contacts need a separate check.

### Sweep

`path` contains 2–4,096 control records `[x,y,z,radius]` with a positive radius. Do not duplicate adjacent controls. The tangent at an interior sample uses the sum of neighbouring unit directions. A projection transports the section axis between samples. A 180° reversal is invalid. If curvature folds the surface, widen the bend, reduce the radius or add intermediate controls.

| Field | Default | Meaning |
| --- | --- | --- |
| `segments` | 32 | 3–1,024 points around each section |
| `steps` | 1 | 1–64 spans per pair of controls. Values above one interpolate XYZ and radius with uniform Catmull–Rom splines. Overshoot to a nonpositive radius fails. |
| `twist` | 0 | Rotation over all sampled rings in degrees from −36,000 to 36,000 |
| `fluting` | 0 | Radial grooves in 0–0.5. The end rings stay circular. |
| `phase` | 0 | Groove phase in radians, magnitude at most 1,000,000 |
| `limit_bends` | false | Allow the builder to reduce local radii at tight bends. Self-intersections can still fail validation. |

The row count is `1 + steps × (path length − 1)`. For `V` vertices the sweep has `2V − 4` triangles. Its end faces use a fan.

### Loft

`rings` holds 2–4,096 sections. Supply the same 3–1,024 XYZ points per section in the same cyclic order. Each point connects to the point at the same index on the next ring. Omit repeated seam vertices. Reverse every ring together if needed.

| `caps` | Connectivity |
| --- | --- |
| `fan` (default) | Triangles anchored at vertex zero. Use convex sections or choose an anchor that sees the entire end polygon. |
| `strip` | Even number of vertices. Walk one edge of a strip, then return along the other edge in reverse. The cap joins corresponding pairs. |
| `closed` | At least three rings. Join the final ring back to the first, as in the lantern's glass wall. |

Open-ended sections receive caps and use `2V − 4` triangles. A closed loft has `2V` triangles. Keep the end rings simple. There is no implicit welding, resampling or general polygon triangulation.

### Lathe

Supply a closed profile as 3–1,024 `[radius,z]` pairs in `section`. Use a strictly positive radius and omit the repeated endpoint. `segments` controls the full turn, defaults to 48 and accepts 3–4,096. A lathe has `2 × segments × section length` triangles and a hole down its axis. Use a cylinder, cone or capped loft for a solid extending to the axis.

## Material layers

Put these fields on entries of `materials` in a [look](schema/look-v1.schema.json). World materials belong on prototypes. The world preview look controls the camera and lighting.

* `detail` samples a solid field in world metres. Patterns are `stone` (default), `bark`, `oxide`, `ripples` and `fabric`. A single analytic field drives colour, roughness and normal variation. Its surface normals leave the silhouette intact. Moving an object changes where it samples the field. The newer `wood`, `planks`, `tiles`, `blocks`, `hewn`, `plaster`, `marble`, `granite`, `concrete`, `metal`, `weave` and `plain` lie on the model instead and move with it. `age` takes `edges`, `dirt`, `streaks`, `rust`, `dust` and `cracks` from 0 to 1. See [patterns and traces of use](surfaces.md#patterns-and-traces-of-use).
* `scale` is 0.0001–10,000 cells per metre, default 2. A nonzero `axis` defaults to `[0,0,1]`. With that default `wood` and `metal` run along the longest side of each body, `[0,0,2]` keeps them upright. `seed` is an unsigned 32-bit integer, default 0. `bump` is 0–2, default 0.18. `contrast` within a detail layer is 0–1, default 0.4. `variation` offsets roughness within −1 to 1, default 0.16. Optional `tint` accepts hex sRGB or a linear three-channel colour in 0–1.
* `emission` is linear RGB radiance, each component 0–100,000, default black. Indirect lighting can sample an emitter. Use a light for predictable illumination from a small source.
* `transmission` requires `metal` equal to zero. `amount` defaults to 1, range 0.0001–1. `ior` defaults to 1.5, range 1–3. The default `attenuation` is white. A white beam takes on that colour after travelling `distance` metres, default 1. Native rays track actual travel. `thickness` is the exported wall estimate in mesh units, default 0.1. Both lengths accept 0.000001–1,000,000.

Each boundary consumes one bounce. For a solid pane seen from outside, use at least two bounces to see an object behind it. A hollow vessel can need four or more. `bounces=0` is a surface preview. The path integrator samples Fresnel reflection, total internal reflection and refracted paths with a bounded roughness perturbation. It tracks one medium at a time. Avoid nested or overlapping transparent volumes. By default, direct shadows approximate a straight light connection through up to 16 interfaces and stop at opaque blockers or the crossing limit. The optional [caustics pass](water.md#trace-light-through-water-and-glass) replaces that estimate for transmitted sunlight in a selected region.

## Lighting and output

A directional source uses `from`. A point or spot source uses `at`. The allowed count remains eight.

| Field | Range and defaults |
| --- | --- |
| Light `radius` | 0–100,000 metres, default 0. A nonzero radius samples a disk facing the surface for softer point or spot shadows. |
| Light `range` | Optional cutoff at 0.000001–2,000,000 metres for point and spot sources. A fourth-power fade softens the inverse-square falloff near the end. |
| Light `spot` | Supply a different `target` position and half angles `inner` and `outer` in degrees. Inner starts at 0. Outer is 0.1–89 and must exceed inner by at least 0.0001. `breakup` in 0–1 modulates the cone. It defaults to 0, as does the unsigned 32-bit `seed`. |
| Light `volume` | 0–100, default 0. Controls visible scattering only when the camera has an atmosphere. |
| Look `atmosphere` | Single scattering from the camera to the nearest surface. Extinction `density` in 0–20 per metre defaults to 0.015. `color` defaults to `b8cade`. `start` defaults to 0 and must be nonnegative and below `distance`. Distance defaults to 150 m, range 0.0001–2,000,000. `anisotropy` defaults to 0.25, range −0.95 to 0.95. `steps` defaults to 4, range 1–24. |
| Look `bloom` | Optional halo from exposed linear radiance. `threshold` defaults to 1, range 0–10,000. `strength` defaults to 0.14, range 0–2. `radius` defaults to 0.026, range 0.001–0.25 as a fraction of image height. Coverage is preserved. |
| Look `contrast` | Log luminance slope around 18% grey before compressing highlights, 0.25–4, default 1. |
| Look `indirect_limit` | Peak RGB clamp for each indirect surface contribution, 0–1,000,000. Default 0 disables it. A low value cuts bright outliers and can darken reflections. |

The camera clips volume samples to the actual light cone, distance limit and first hit. A transparent background retains its alpha. The atmosphere and halo apply only to beauty. The query limit charges `steps × number of volume lights` per primary in addition to surface paths. Bloom and denoising use the 8,388,608-pixel reconstruction limit. The limit on total visibility queries remains 3,221,225,472.

## Interchange

Studio glTF/GLB carries the camera and [punctual light parameters](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_lights_punctual/README.md), including spot angles and range. Game and world GLBs leave lighting to the host. Material exports use [transmission](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_transmission/README.md), [index of refraction](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_ior/README.md), [volume](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_volume/README.md) and [emissive strength](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_emissive_strength/README.md) where applicable. These are optional extensions. Check support in your viewer.

Base material colours and existing texture tiles travel with the mesh. The native `detail` field, area radius, cone breakup, atmospheric scattering, tone settings and bloom are evaluated during rendering. They are not baked into a GLB. Keep the model and look JSON to reproduce the PNG.
