# Natural scenes in TheoScript 1.3.5

Build the [brook study](../examples/script/brook.ths) with the same executable you plan to use for export. The scene uses one editable text file and no external meshes or texture files.

```sh
theo info --check
theo spec script nature
theo script examples/script/brook.ths --check --draft
theo script examples/script/brook.ths --check
theo script examples/script/brook.ths -o crossing01 --preview --device auto
theo script examples/script/brook.ths -o crossing02 --godot-only
```

Read `check.script`, `check.nature` and `check.meshopt` in the first response. Use a fresh directory for each build. [TheoScript](theoscript.md) describes the coordinate system, material declarations, placement and editing. Run `theo spec meshopt` for [lossless transport](meshopt.md).

## Start with the bank

```text
world Bend seed=57
camera 1,-4,1.8 0,0,.4 fov=42
mat Clay 816657 detail=stone frequency=4 bump=.21 wet=.01,.42 wear=.53 moss=56652c,.31
model Bend at=0,0,0 bake=auto atlas=256
  boulder Clay .48,.43,.33 layers=2 at=.91,.44,.03
  root Bark/Bronze 1.7,1.1,1.7,.54 1,.5,.5,.35 .98,-1,0,.07 forks=4 reach=.92 floor=-.03 around=auto moss=Moss
end
```

* The fourth coordinate of a root or branch point is its **radius**. A slash-separated palette provides bark colours. `grain` replaces the rib palette. `ribs`, `fibres`, `twist` and `flute` control the lengthwise ridges.
* `forks=5` grows five tapering side branches with smaller tips. The limit is 24. `reach=1.1` sets their approximate length in metres. `floor=0` guides the tips toward a local ground height. Omit the floor for aerial branches. Both need forks.
* `flatten=.3` compresses the vertical part of each cross-section in its own tangent plane. The range is 0 through .82. The default with forks is .32. A vertical trunk stays round. `moss=Moss` on a root names a material for separate geometry.
* `boulder Clay .5,.35,.4 layers=3` adds three irregular strata. Use 1 through 6 for bedding or leave it at 0. `wear` on a boulder controls its outline.
* `around=auto` on roots and `rocks=auto` on streams inspect up to 128 **earlier boulders in the same model**, including transformed ones. Write `around=.9,.4,0,.42|1.1,-.3,0,.28` to set centre/radius guides explicitly. The limits are 12 manual root contacts and 64 manual stream contacts. Manual guides are local to the current shape, before its transform. Automatic contacts approximate the rocks with their centre and radii. They steer a curve or raise a wave. They do not perform a boolean cut. Inspect the result from a second angle.

## Draw water from source to outlet

```text
world Cascade seed=8
camera 1,-4,1.7 0,0,.28 fov=38
model Creek at=0,0,0
  boulder Stone .35,.34,.21 at=-.28,-.35,0 layers=2
  fall Water 0,1.9,1.6,1.5 0,1.4,1.53,1.4 .12,1,0,1.3 streams=6 splash=86 steps=8
  brook Water 0,1.4,.02,2 0,-.2,0,2.4 .16,-2,-.08,2.6 rocks=auto impact=auto bank=Stone stones=8 radius=.32 waves=.036 foamlines=16 flecks=40
end
```

Water guides carry the **full width**. A brook needs motion in XY and a gentle bend relative to its width. A fall spans local X and faces negative Y. Rotate the shape to face elsewhere. Keep a little overlap between the dropping and receiving surfaces.

| Control | Effect |
| --- | --- |
| `steps=12 across=24 depth=.25 waves=.03` | Samples per segment and across the width, solid depth and wave amplitude in metres. Limits are 24, 64 and .4 for steps, across and waves. |
| `bank=Clay/Stone edge=both stones=11 radius=.27` | Populate the selected banks. Choose left, right or both relative to the flow. Up to 96 stones per bank. These stones also disturb the current. |
| `rocks=auto` | Rocks intersecting the surface produce bow waves, a trailing wake and froth. Keep guide stones in the same model. |
| `streams=8 splash=100` | Split a fall into up to 16 tapered ribbons over a smooth lip. Add up to 640 foam particles and droplets at its foot. |
| `impact=auto` | On the receiving brook, match up to 12 earlier falls in this model. `impact=x,y,z,radius` or multiple guides joined with `|` work across models. Rings and broken crests follow the displaced surface. |
| `foam=Foam/Cloud foamlines=20 foamwidth=.012 flecks=90 broken=true` | Use declared materials. Up to 56 foam lines and 1,600 flecks. Multiple streams, wakes and impacts enable broken lines automatically. |

Water geometry and droplets are deterministic snapshots. The name `Water` alone gives a simple material. For refraction, attenuation and animated procedural ripples in a native render, copy the explicit `material Water` from the [brook](../examples/script/brook.ths). Check [water](water.md) for optical parameters. A game needs its own animation and lighting.

## Vary repeated objects

```text
world Scree seed=417
model Shard variants=3
  boulder Stone .39,.26,.18 layers=2
end
trail Shard 14 0,0,0 1.5,2,.1 1,5,0 jitter=.26 scale=.62,1.3
move Shard 2 .12,0,0
```

`variants=N` on a model or recipe asset builds N seeded prototypes, up to 16. Place the family at least N times. A shuffled group uses every member and avoids an immediate repeat across group boundaries. Movements keep the chosen member. Size and yaw remain independent placement options. Choose a shape that actually varies with its seed. A fixed box or a shape with its own fixed seed can look identical in each variant. This feature spends extra stored triangles for variety. Placing copies does not duplicate that stored geometry.

## Transfer surfaces to a GLB

* `wet=.02,.36` specifies the waterline and width of the damp transition in metres. `wear=.5` varies the highlights according to slope and noise. `moss=58662c,.25` specifies deposit colour and coverage. A lone coverage uses a green default. These are material controls. They do not chip geometry. A missing detail pattern defaults to stone.
* `model Wall at=0,0,0 bake=auto atlas=512` bakes the static colour, roughness, metallic and tangent normal into three embedded PNG maps on a shared UV atlas. The default side for auto is 512. Use powers of two from 32 to 2048. The combined map uses green for roughness and blue for metallic. `bake=true` still selects normal-only baking with an explicit atlas.
* UV resolution, clamping, conversion to 8-bit pixels and filtering can change the appearance of the original procedural material. [Meshopt](meshopt.md) preserves the **already exported bytes**. It does not change this baking step. Check the exported GLB in the destination renderer.
* The maps are static in prototype coordinates. Put a shoreline model at the origin and use world-sized shape coordinates to align its baked waterline. Copies at other elevations share the same maps. Use separate materials or geometry where wetness has to differ. Lighting, atmosphere, time, caustics and dynamic wetness remain renderer settings.
* In world v1 JSON, specify `"atlas":512,"bake_normals":{"surface":true}`. Identical low and high meshes use the corresponding face. A different high mesh or reduced level uses the existing part-matched projection for normals. Inspect `normal_map` and its miss count per level.
* `--draft` only skips automatic atlas baking during `--check` or `--preview`. Check the full source again before export. A draft can pass even if the full atlas or projection later exceeds a limit.

## Direct light through an opening

```text
world Window seed=7
camera 0,-6,2 0,0,.8 fov=38
studio {"size":[640,360],"samples":12,"denoise":true,"atmosphere":{"density":0.009,"steps":12}}
bounce 3 0,1,5,2,.35 -3,1,2,1.6,.24 sky=true paths=1
shaft 1.5,1.2,6 0,0,0 410 color=ffe2b7 cone=6,18 volume=1.8 breakup=.87 seed=9
model Floor at=0,0,0
  box Stone 0,0,-.1 8,8,.2
  boulder Bronze .42,.41,.5 at=.1,.1,.4
end
```

`bounce` sets a depth from 1 to 6. A guide is `x,y,z,radius[,weight]`. Place up to four at actual openings or bright surfaces. Each diffuse hit chooses a useful visible-side direction by its angle and apparent size. The weight defaults to .32 and cannot exceed .85. Guides bias sampling, they add no light. `paths=1..4` controls path count. `sky=true` adds a shadow-tested sky sample at the diffuse depth limit where supported. It can cost more rays. In studio JSON use `indirect.guides` and `indirect.sky_exit`. Keep `guide` and `guides` mutually exclusive. Set `bounces` and `indirect` only once.

`shaft` sets a spotlight from source to target with positive power. Cone angles are inner and outer half-angles in degrees. Keep the outer angle at most 89. Options include `color volume radius range breakup seed scale rotate cutoff softness`. Set `studio` atmosphere first if desired. Otherwise the first shaft creates a light mist. A shaft counts toward the eight-light limit. Adjust atmosphere and the breakup pattern before raising exposure. The projected pattern and volume need to be recreated for another renderer.
