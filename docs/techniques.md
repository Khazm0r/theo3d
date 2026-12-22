# Techniques for difficult things

Recipes for things that no single command builds. Every block is a complete scene and also a file in [examples/script/techniques](../examples/script/techniques). Read only the section you need. The tables say what lower and higher values did in test pictures.

[Sails and awnings](#sails-and-awnings) · [Cloth](#cloth) · [Ropes, chains and nets](#ropes-chains-and-nets) · [Snow](#snow) · [Fur and thatch](#fur-and-thatch) · [Mountains](#mountains-and-far-background) · [Reading a picture](#reading-a-concept-picture)

**The `grab` stroke** pulls a surface like a hand: points on `path` move by `delta`, those at the distance `radius` stay. `subdivide` creates the points, each step costs four times the triangles. The JSON of a `part` always uses metres. More in [sculpting](sculpt.md).

## Sails and awnings

For cloth stretched between fixed points.

![A red sail sags between four posts, a striped awning hangs above a door](atelier/technique-sails.png)

```text
world Sails seed=3
camera -1.9,-6.7,1.6 1.4,.4,2.1 fov=48
studio size=960,540 samples=64 bounces=2 denoise background=b9cbd8 sky=8fb0d8,e9e2d2,8a765e exposure=.15
light from=-3,-1.9,4 power=4 color=ffe2b4 angle=1
mat Sand c4ae8a detail=stone rough=.95 contrast=.12
mat Wall d8c8ae detail=stone rough=.95 frequency=1 contrast=.12
mat Red b8323a 7a1f29 texture=brick scale=.3,.13 texels=512 rough=.9 smooth=80
mat Stripe e6dcc6 2f6f78 texture=checker scale=5,.001 texels=512 rough=.9 smooth=80
mat Teal 2f6f78 rough=.9
mat Cord b39a70 rough=.9 smooth=60
model Yard at=0,0
  box Sand 0,0,-.1 60,40,.2
  box Wall 2,3.2,2 18,.4,4
  box Bark 6.5,2.98,1.05 1.1,.1,2.1
end
model Sail at=0,0
  part Red {"shape":{"box":[4,3,0.02]},"ops":[{"move":[0,0,3]}],"sculpt":{"subdivide":4,"strokes":[{"brush":"grab","path":[[-2,-1.5,3]],"radius":3,"delta":[-0.1,-0.1,0.8],"strength":1,"falloff":"sharp"},{"brush":"grab","path":[[2,1.5,3]],"radius":3,"delta":[0.1,0.1,0.5],"strength":1,"falloff":"sharp"},{"brush":"grab","path":[[0,0,3]],"radius":2.4,"delta":[0,0,-0.75],"strength":1},{"brush":"grab","path":[[0,-1.5,3]],"radius":1.8,"delta":[0,0.4,0],"strength":1,"mirror":"y"}]}}
  part Cord {"shape":{"sweep":{"path":[[-2,-1.5,3,0.022],[2,-1.5,3,0.022]],"segments":6,"steps":24}},"sculpt":{"strokes":[{"brush":"grab","path":[[-2,-1.5,3]],"radius":3,"delta":[-0.1,-0.1,0.8],"strength":1,"falloff":"sharp"},{"brush":"grab","path":[[2,1.5,3]],"radius":3,"delta":[0.1,0.1,0.5],"strength":1,"falloff":"sharp"},{"brush":"grab","path":[[0,0,3]],"radius":2.4,"delta":[0,0,-0.75],"strength":1},{"brush":"grab","path":[[0,-1.5,3]],"radius":1.8,"delta":[0,0.4,0],"strength":1,"mirror":"y"}]}}
  tube Bark -2.14,-1.64,0,.07 -2.14,-1.64,3.95,.06 repeat=2 by=4.28,3.28
  tube Bark 2.04,-1.54,0,.07 2.04,-1.54,3.2,.06 repeat=2 by=-4.08,3.08
  hoop Cord 2.04,-1.54,2.95 .067 .013 repeat=4 by=0,0,.026
  tube Cord 2.04,-1.54,3.02,.012 3.4,-2.6,0,.012
end
model Awning at=6.5,2.98,2.3
  part Stripe {"shape":{"box":[2.4,1.3,0.015]},"ops":[{"rotate":[24,0,0]},{"move":[0,-0.6,0.25]}],"sculpt":{"subdivide":4,"strokes":[{"brush":"grab","path":[[-0.7,-0.6,0.25],[0.7,-0.6,0.25]],"radius":0.62,"delta":[0,0,-0.14],"strength":1}]}}
  cylinder Teal -1.08,-1.19,-.02 .12 .012 angle=90,0,0 repeat=10 by=.24,0
  beam Bark -1.1,-1.17,-.02 -1.1,.05,-.35 .04 .04 repeat=2 by=2.2,0
end
```

Start with a flat sheet. The strokes lift two corners, let the middle sag and draw the long edges inwards. **Whatever gets the same strokes follows the cloth**: the edge rope is a straight sweep with the same list.

| Number | Low and high |
| --- | --- |
| Sag, `delta` −.75 | −.3 is taut, −1.6 a hammock. |
| Its `radius` 2.4 | Just below the distance to the corners, here 2.5. 1.6 hangs a bag into the sheet, 4 pulls the corners off their posts. |
| `falloff` of the corners | `sharp` gives a taut tip, the default a round shoulder. |
| `subdivide` 4 | 3 is enough from a distance. 2 shows kinks and the rope leaves the edge. |
| `texture=brick scale=.3,.13` | Sewn panels of .83 × .62 m. Half the numbers double the panels, 1,.4 is a brick wall. `checker` with `scale=5,.001` makes stripes. |

**Mistakes.** Seams change direction where the cloth is steeper than 45°: use `material` with `"projection":"xy"`. `sculpt_miss` means that a stroke reaches no point: enlarge its radius. A `gap` hint names the offset between corner and post.

**Cost.** Sheet 3,072 triangles, edge rope 296. Far away use a `loft` of the outline, once below and once 2 cm above, with `caps=strip`: 36 triangles for ten points, but it bends in one direction only.

## Cloth

For banners, curtains, blankets and bunting.

![Bunting above a banner, two curtains and a table with a striped blanket](atelier/technique-cloth.png)

```text
world Cloth seed=5
camera -1.1,-5.2,1.6 .1,.3,1.42 fov=41
studio size=960,540 samples=64 bounces=2 denoise background=c4d2da sky=a9c0d8,efe6d6,6b5a48
light from=-3,-3.4,3.8 power=3.8 color=ffe6c4 angle=2
mat Plaster d9d2c4 detail=stone frequency=1 rough=.95 contrast=.12
mat Oak 7a5534 4a3018 texture=grain scale=1,1 texels=256 rough=.7
mat Blue 35568a detail=fabric frequency=6 bump=.04 rough=.9 smooth=80
mat Wine 8a2f3c detail=fabric frequency=6 bump=.04 rough=.9 smooth=80
mat Ochre d0a040 detail=fabric frequency=6 bump=.04 rough=.9 smooth=80
mat Wool d6c7a2 9c4a3a texture=checker scale=.001,5 texels=512 rough=1 smooth=80
mat Twine d9cda8 rough=.9
model Room at=0,0
  box Plaster 0,1,1.5 12,.2,3
  box Stone 0,-1,-.05 40,4.2,.1
  box Bark .1,.88,1.05 1.1,.06,2.1
end
model Banner at=-1.7,.8,2.3
  banner Blue .8 1.7 trim=Gold folds=2 notch=.2 fray=0 wind=0 sag=.05
  cylinder Oak 0,0,.02 .025 1 angle=0,90,0
end
model Curtain at=.1,.72,2.25
  cloth Wine .5 2.15 folds=6 wind=0 sag=0 flare=.25 at=-.42,0,0
  cloth Wine .5 2.15 folds=6 wind=0 sag=0 flare=.25 at=.42,0,0
  cylinder Iron 0,0,.03 .02 1.7 angle=0,90,0
end
model Bench at=1.55,-.7,0
  box Oak 0,0,.72 1.5,.7,.06
  box Oak -.68,-.28,.35 .07,.07,.7 repeat=2 by=1.36,0,0
  box Oak -.68,.28,.35 .07,.07,.7 repeat=2 by=1.36,0,0
  part Wool {"shape":{"loft":{"rings":[[[-0.45,0.3,0.75],[-0.45,-0.355,0.75],[-0.45,-0.36,0.25],[-0.45,-0.375,0.25],[-0.45,-0.37,0.77],[-0.45,0.3,0.77]],[[0.45,0.3,0.75],[0.45,-0.355,0.75],[0.45,-0.36,0.25],[0.45,-0.375,0.25],[0.45,-0.37,0.77],[0.45,0.3,0.77]]],"caps":"strip"}},"sculpt":{"subdivide":4,"strokes":[{"brush":"grab","path":[[-0.3,-0.37,0.2],[-0.3,-0.37,0.6]],"radius":0.13,"delta":[0,-0.06,0],"strength":1},{"brush":"grab","path":[[0,-0.37,0.2],[0,-0.37,0.55]],"radius":0.13,"delta":[0,-0.05,0],"strength":1},{"brush":"grab","path":[[0.3,-0.37,0.2],[0.3,-0.37,0.62]],"radius":0.13,"delta":[0,-0.07,0],"strength":1}]}}
end
model Line at=0,-.3,2.55
  tube Twine -3,0,.4,.009 -1.5,0,.1,.009 0,0,0,.009 1.5,0,.1,.009 3,0,.4,.009 steps=6
end
model FlagA
  cloth Ochre .26 .32 folds=1 flare=-.8 wind=.03 sag=0
end
model FlagB
  cloth Blue .26 .32 folds=1 flare=-.8 wind=-.03 sag=0
end
trail FlagA 5 -2.4,-.3,2.81 -1.2,-.3,2.62 0,-.3,2.55 1.2,-.3,2.62 2.4,-.3,2.81
trail FlagB 4 -1.8,-.3,2.69 -.6,-.3,2.57 .6,-.3,2.57 1.8,-.3,2.69
```

`cloth` and `banner` hang from their top centre. The blanket is a `loft` between its bent side view at the left and at the right end. Three upright strokes make its folds.

| Number | Low and high |
| --- | --- |
| `folds=6` | 2 looks like a board, 12 like fine stripes. |
| `flare=.25` | Widens the hem. 1.2 is a tent, −.8 a pennant. |
| `wind=0` | −.6 swings the hem towards the viewer (−Y), .4 pushes a curtain into its wall. |
| `sag=0` | Lowers the middle of the top edge. .2 tears a curtain off its rod. |
| `notch=.2`, `fray=0` | `notch=.7` leaves two ribbons, `fray=.4` rags. |
| Stroke `radius` .13 | Under half the distance between folds. .05 makes dents, .3 one bulge. |

The bunting line is a parabola: `z = height × (x / half length)²`. Give each colour its own `trail` over every second point.

**Mistakes.** A blanket like cardboard: `subdivide` 2 has no points for folds.

**Cost.** Curtain 2,152, banner 1,000, flag 392, blanket 5,120.

## Ropes, chains and nets

For everything that hangs between two points, with its knots and coils.

![A jetty with a rope and a chain between posts, a coil and a hanging net](atelier/technique-ropes.png)

```text
world Ropes seed=5
camera -1.1,-4.6,1.75 .1,0,.75 fov=42
studio size=960,540 samples=64 bounces=2 denoise background=c4d2da sky=a9c0d8,efe6d6,54707c
light from=-3,-3.4,3.8 power=3.8 color=ffe6c4 angle=2
mat Plank 9a8468 5f4c3a texture=grain scale=1,1 texels=256 rough=.8
mat Post 6a4c36 detail=bark frequency=3 rough=.85
mat Hemp c2a274 detail=fabric frequency=40 bump=.1 rough=.95 smooth=60
mat Twine d9cda8 rough=.9
mat Steel 5d5f66 rough=.4 metal=.8 smooth=60
mat Sea 3f6470 detail=ripples frequency=1 bump=.15 rough=.15
model Quay at=0,0
  box Sea 0,20,-.7 80,80,.1
  box Plank -3.4,0,-.05 .22,3,.1 repeat=30 by=.235,0,0
  tube Post -2,.9,-.6,.12 -2,.9,.9,.11 sides=14 repeat=3 by=1.8,0,0
  tube Post 1.6,-.5,0,.05 1.6,-.5,1.7,.045 repeat=2 by=1.5,0,0
  cylinder Post 2.35,-.5,1.66 .035 1.7 angle=0,90,0
end
model Lines at=0,0
  rope Hemp -2,.76,.72,.035 -1.78,.76,.58,.035 -1.55,.76,.48,.035 -1.33,.76,.42,.035 -1.1,.76,.4,.035 -.88,.76,.42,.035 -.65,.76,.48,.035 -.43,.76,.58,.035 -.2,.76,.72,.035 turns=9
  hoop Hemp -2,.9,.65 .13 .03 repeat=3 by=0,0,.055
  hoop Hemp -.2,.9,.65 .13 .03 repeat=3 by=0,0,.055
  spray Hemp 14 .04,.03,.04 .05,.03,.03 tilt=60 at=-.2,.75,.71
  tube Hemp -.2,.74,.7,.028 -.12,.7,.5,.028 -.16,.7,.3,.02 steps=6
end
model Coil at=-.9,-.75,.03
  hoop Hemp 0,0,0 .3 .03 repeat=4 by=.006,0,.052
  hoop Hemp 0,0,0 .235 .03 repeat=3 by=0,.008,.054
  hoop Hemp 0,0,0 .17 .03 repeat=2 by=0,0,.054
  tube Hemp .3,0,.18,.03 .42,-.2,.02,.03 .7,-.3,0,.03 1,-.15,0,.03 steps=6
end
model Link
  part Steel {"shape":{"torus":{"major":0.045,"minor":0.012,"segments":14,"rings":6}},"ops":[{"scale":[1.4,1,1]},{"rotate":[45,0,0]}]}
  part Steel {"shape":{"torus":{"major":0.045,"minor":0.012,"segments":14,"rings":6}},"ops":[{"scale":[1.4,1,1]},{"rotate":[-45,0,0]},{"move":[0.095,0,0]}]}
end
trail Link 10 -.08,.76,.7 .35,.76,.54 .7,.76,.5 1.05,.76,.54 1.45,.76,.7
model Mesh
  tube Twine -.05,0,0,.007 .05,0,-.1,.007 steps=1 sides=5 repeat=11 by=0,0,-.1
  tube Twine .05,0,0,.007 -.05,0,-.1,.007 steps=1 sides=5 repeat=11 by=0,0,-.1
end
trail Mesh 14 1.7,-.54,1.62 2.35,-.6,1.5 3,-.54,1.62
```

| Number | Low and high |
| --- | --- |
| Points of `rope` | It runs straight between them. Three give a V, nine a curve. |
| `turns=9` | About length ÷ (6 × radius). 3 looks like loose strands, 30 like a cable. |
| `steps=6` of `tube` | Curves through three points, 1 leaves kinks. Good for thin and distant ropes. |
| `trail Link 10` | Length ÷ .19, plus one. With 6 the links float apart. |
| `trail Mesh 14` | Length ÷ .1, the width of one mesh, plus one. |

A lashing is stacked `hoop`s, a knot a small `spray` with a loose `tube` end, a coil three stacks of hoops. A chain straight down needs no trail: `hoop Steel 0,0,0 .045 .012 rot=90,0,0 repeat=8 by=0,0,-.14` and the same with `rot=0,90,0 at=0,0,-.07`.

**Mistakes.** Links beside each other like steps: copies never tilt. Up to 20° of slope holds, 40° falls apart. Place steeper links by hand.

**Cost.** Rope 1,150 per turn, short `tube` 256, `hoop` 384. Link 336 and mesh 352 are stored once.

## Snow

For fallen snow on ground, roofs and wood.

![A hut and a tree under snow, drifts at the walls and a trodden path to the door](atelier/technique-snow.png)

```text
world Snow seed=5
camera -2.7,-6.4,1.75 .35,0,1.25 fov=46
studio size=960,540 samples=64 bounces=2 denoise background=aebdd2 sky=8fa6c8,dfe3ee,8f95a8
light from=-4,-1.6,2.2 power=3.4 color=ffdcb4 angle=1
mat Snow eef2fa rough=.9 smooth=120 detail=stone frequency=1.2 bump=.05 contrast=.03
mat Dusted 5d4231 detail=bark frequency=3 rough=.8 smooth=60 moss=eef2fb,.45
mat Wood 6a4a34 3a2719 texture=grain scale=1,1 texels=256 rough=.8
mat Slate 565a66 rough=.8
mat Ice d6e8f5 rough=.1 smooth=80
model Ground at=0,0
  part Snow {"shape":{"box":[24,24,0.6]},"ops":[{"move":[0,4,-0.05]}],"sculpt":{"subdivide":6,"strokes":[{"brush":"grab","path":[[-1.6,-8,0.25],[-0.8,-3.5,0.25],[0.7,-1.8,0.25],[0.6,0,0.25]],"radius":0.9,"delta":[0,0,-0.28],"strength":1},{"brush":"grab","path":[[1.3,0,0.25],[3,0,0.25]],"radius":1,"delta":[0,0,0.55],"strength":1,"falloff":"sharp"},{"brush":"grab","path":[[-0.1,0.3,0.25],[-0.1,2.4,0.25]],"radius":1.2,"delta":[0,0,0.75],"strength":1,"falloff":"sharp"}]}}
end
model Hut at=1.4,1.2
  loft Wood -1.5,-1.2,0|-1.5,1.2,0|-1.5,1.2,2.44|-1.5,0,3.28|-1.5,-1.2,2.44 1.5,-1.2,0|1.5,1.2,0|1.5,1.2,2.44|1.5,0,3.28|1.5,-1.2,2.44
  box Bark -.8,-1.21,1 .9,.06,2
  box Slate 0,-.85,2.72 3.6,2.1,.08 angle=35,0,0
  box Slate 0,.85,2.72 3.6,2.1,.08 angle=-35,0,0
  part Snow {"shape":{"box":[3.7,2.2,0.24]},"ops":[{"rotate":[35,0,0]},{"move":[0,-0.87,2.85]}],"sculpt":{"subdivide":4,"relax":0.2}}
  part Snow {"shape":{"box":[3.7,2.2,0.24]},"ops":[{"rotate":[-35,0,0]},{"move":[0,0.87,2.85]}],"sculpt":{"subdivide":4,"relax":0.2}}
  spray Ice 34 1.75,.015,.02 .02,.02,.14 tilt=3 sides=8 at=0,-1.72,2.06
end
model Tree at=-2.1,.7
  tube Dusted 0,0,0,.2 .08,0,1.2,.15 -.08,.1,2.4,.1 .1,0,3.5,.03 steps=4
  tube Dusted .05,0,1.3,.09 -.7,-.1,1.9,.06 -1.5,-.2,2.1,.02 steps=4
  tube Snow -.25,0,1.64,.02 -.7,-.1,1.95,.055 -1.1,-.15,2.08,.045 -1.45,-.2,2.13,.015 steps=4
  tube Dusted 0,0,1.9,.08 .7,-.1,2.3,.05 1.3,-.1,2.35,.02 steps=4
  tube Snow .2,0,2.11,.02 .7,-.1,2.35,.045 1,-.1,2.39,.035 1.27,-.1,2.38,.015 steps=4
end
model Fence at=-4.2,-1.2
  tube Dusted 0,0,0,.06 0,0,1.05,.055 repeat=3 by=1.1,0
  tube Dusted -.6,0,.8,.035 2.6,0,.8,.035
  orb Snow 0,0,1.06 .085,.085,.07 repeat=3 by=1.1,0
  tube Snow -.55,0,.83,.03 2.55,0,.83,.03 sides=8
end
```

* **Ground** is one sheet with `grab` strokes: down for the path, up along the walls for drifts. Separate lumps look like eggs.
* **Roof**: a slab at the angle of the roof with `relax`.
* **Branch**: a `tube` of nearly the same radius, raised by .8 of it, that starts away from the trunk.
* **Dusting**: `moss=eef2fb,.45` in `mat` whitens what faces up.

| Number | Low and high |
| --- | --- |
| `relax` .2 | 0 is a board, .7 an oval that bares the roof. |
| Ground `subdivide` 6 | A point every 24 ÷ 64 = .38 m. With 4 the path disappears. |
| Path `radius` .9 | .4 is a ragged furrow. Take twice the point distance or more. |
| Drift `falloff` | `sharp` leans against the wall, the default is a round heap. |
| Dusting .45 | .1 is invisible, .8 paints the trunk white. |
| Icicle `tilt` 3 | 25 looks like broken teeth. |

**Mistakes.** For patches on a floor `boulder Snow .8,.55,.07 wear=.1 sides=40` works, from `wear=.15` they grow spikes. Footprints need finer points than this ground has.

**Cost.** Ground 49,152, roof slab 3,072, icicle 48, snow on a branch 256.

## Fur and thatch

For straw roofs, hanging pelts and rough coats.

![A thatched shelter with three pelts hanging from its beam](atelier/technique-fur.png)

```text
world Fur seed=5
camera -1.7,-4,1.55 -.05,0,1.42 fov=44
studio size=960,540 samples=64 bounces=2 denoise background=c4d2da sky=a9c0d8,efe6d6,8a765e exposure=.1
light from=-3,-4,3.2 power=4 color=ffe2bc angle=2
mat Clay a8977a detail=stone rough=.95 contrast=.12
mat Plaster d6ccb8 detail=stone frequency=1 rough=.95 contrast=.12
mat Under 5a3c29 rough=1
mat Fur 74513a rough=1
mat Tip 94704f rough=1
mat Hide b7a688 rough=1
mat Wool d9ccb4 rough=1
mat Reed 8a6d3a rough=.95
mat Husk a88a4c rough=.95
mat Straw c8a55c rough=.95
model Hut at=0,0
  box Clay 0,0,-.1 40,30,.2
  box Plaster 0,1.3,1.2 3.4,.2,2.4
  tube Bark -1.6,-.6,0,.06 -1.6,-.6,1.9,.05 repeat=2 by=3.2,0
  cylinder Bark 0,-.6,1.88 .05 3.6 angle=0,90,0
  beam Bark -1.6,-.9,1.7 -1.6,1.4,2.85 .06 .08 repeat=5 by=.8,0
end
model Thatch at=0,.25,2.36
  part Reed {"shape":{"box":[3.9,2.9,0.24]},"ops":[{"rotate":[27,0,0]}],"sculpt":{"subdivide":3,"relax":0.2}}
  spray Reed/Husk/Straw/Straw 1500 1.95,.03,1.38 .016,.016,.26 tilt=5 rot=-63,0,0 at=0,-.06,.13
  spray Reed/Husk/Straw 500 1.93,.07,.06 .016,.016,.24 tilt=7 rot=-63,0,0 at=0,-1.24,-.62
end
model Pelt
  robe Under 0,0,0,.1,.02 0,0,.1,.27,.04 0,0,.45,.23,.05 0,0,.85,.29,.05 0,0,1.03,.14,.04 folds=5
  spray Under/Fur/Fur/Tip 1500 .25,.05,.48 .009,.007,.1 tilt=12 at=0,-.02,.5
end
model Fleece
  robe Hide 0,0,0,.1,.02 0,0,.1,.27,.04 0,0,.45,.23,.05 0,0,.85,.29,.05 0,0,1.03,.14,.04 folds=5
  spray Hide/Wool/Wool 1100 .25,.05,.48 .013,.011,.07 tilt=28 at=0,-.02,.5
end
put Pelt -.95,-.6,.8
put Fleece -.2,-.6,.8
put Pelt .55,-.6,.78 yaw=5
```

`spray` turns each tuft around Z, so its length must be the **third** radius. That fits hanging pelts. Lay a roof down with `rot=-(90 − pitch),0,0`, here −63 for 27°. A body in the darkest colour closes the gaps.

| Number | Low and high |
| --- | --- |
| 1500 tufts per pelt | 400 shows bare skin. |
| Radii `.009,.007,.1` | .02 looks like leaves, length .2 like long hair. |
| `tilt=12` | 3 is combed, 45 bristles. |
| 1500 stalks on 11 m² | 500 shows the slab. |
| Thatch `tilt=5` | 20 is a heap of hay. |
| Second `spray` at the eaves | Without it the roof ends like a plank. |

**Mistakes.** Straw in all directions: the length is in the wrong radius. Fur like straw: too much contrast, name the main colour twice. Tufts do not follow round bodies: on an animal they look like a saddle blanket. There is no good recipe for that yet.

**Cost.** 24 per tuft: pelt 36,000, roof 49,000. Place one pelt several times. Farther away use fewer and thicker tufts.

## Mountains and far background

For everything behind the last place one can reach.

![Three layers: firs and green hills, a snowy range, paler peaks behind](atelier/technique-mountains.png)

```text
world Mountains seed=5 far=2000
camera 0,0,5 0,100,21 fov=38
studio {"size":[960,540],"samples":32,"bounces":1,"denoise":true,"background":"c9d6e6","sky":{"zenith":"7f9cc4","horizon":"e6e2da","ground":"5b5f55"},"atmosphere":{"density":0.0014,"color":"c9d6e6","start":60,"distance":2000,"steps":1}}
light from=-4,-.9,1.9 power=4 color=ffe3c0 angle=1
material Alp {"color":"4f5564","roughness":0.95,"detail":{"pattern":"stone","scale":0.12,"bump":0.35,"deposit":{"color":"f3f5fb","coverage":0.52,"scale":0.09,"slope":0.9,"roughness":0.9}}}
mat Meadow 8f9a62 detail=moss rough=1 frequency=.5
mat Needle 34482f rough=1
mat Trunk 4a3a2c rough=1
mat Hill 4d5f43 detail=foliage frequency=.3 rough=1
model Fir
  fir Needle 11 tiers=9 arms=6 pairs=1 stem=Trunk
end
model Land at=0,0
  box Meadow 0,300,-1 1600,900,2
  boulder Hill 120,40,20 wear=.2 sides=40 at=-120,200,-3
  boulder Hill 150,50,16 wear=.2 sides=40 at=120,210,0
end
model Range
  loft Alp -150,0,4|-150,-27,2|-150,-60,0|-158,70,0 -122,0,24|-122,-16,10|-123,-36,0|-128,70,0 -100,0,44|-102,-27,26|-106,-60,0|-103,70,0 -84,0,46|-86,-16,19|-89,-36,0|-86,70,0 -66,0,64|-68,-27,37|-70,-60,0|-66,70,0 -48,0,46|-46,-16,19|-42,-36,0|-46,70,0 -34,0,56|-32,-27,32|-30,-60,0|-31,70,0 -22,0,58|-22,-16,24|-22,-36,0|-26,70,0 -6,0,86|-8,-27,50|-12,-60,0|-9,70,0 8,0,90|6,-16,38|3,-36,0|7,70,0 20,0,108|18,-27,63|16,-60,0|20,70,0 33,0,86|35,-16,36|39,-36,0|34,70,0 47,0,80|49,-27,46|51,-60,0|50,70,0 62,0,54|61,-16,23|58,-36,0|59,70,0 76,0,60|74,-27,35|70,-60,0|75,70,0 90,0,66|88,-27,38|86,-60,0|90,70,0 106,0,44|108,-16,18|110,-36,0|108,70,0 126,0,28|128,-27,16|132,-60,0|130,70,0 160,0,3|160,-16,1|160,-36,0|167,70,0
end
put Range 0,340
put Range 90,620 scale=1.45
put Range -330,640 scale=1.3
scatter Fir 70 -140,120,150,165 scale=.6,1.2 spacing=4
```

Each ring of the `loft` is a slice, from left to right: crest, middle of the slope, front foot, back foot. Alternate **ribs** and **gullies**: a gully has a lower crest and reaches only .6 as far forward. The same range, larger and shifted, makes the next layer.

| Number | Low and high |
| --- | --- |
| `density` .0014 | Haze covers 1 − e^(−density × (distance − `start`)): 32 % at 340 m, 54 % at 620 m. .0003 glues the layers together, .005 erases the last one. |
| `coverage` .52 | .3 is bare rock, .75 nearly all white. |
| Deposit `scale` .09 | .5 gives speckles and makes the range look small. |
| `light from` | From the side each rib gets a bright and a dark face. From the front they turn flat, from behind grey. |

`background` and haze need the same colour. `far` must exceed the largest distance. A game file contains no haze: use the engine's fog or paler materials.

**Leave coarse**: ranges, hills and all that stands behind haze. Trees cost most.

**Mistakes.** `intersection`: the feet of neighbouring rings cross, keep their X in order. A saw blade: crests with equal heights or distances. The flat faces show when you come closer than in this picture.

**Cost.** Range 148, hill 396, fir 6,216, each stored once.

## Reading a concept picture

Before modelling, turn pixels into metres. Rows count from the top.

![Left the picture with measured rows, right the scene built from these numbers](atelier/technique-reading.png)

1. **Horizon** `hor`: where flat ground ends or level edges meet.
2. **Focal length** `f = picture height / 2 / tan(fov / 2)`. `fov` is vertical, start with 42.
3. **Camera height** from a person of 1.75 m: `h = 1.75 × (feet − hor) / (feet − head)`.
4. **Any point**: distance `y = h × f / (foot − hor)`, side `x = (column − width / 2) × y / f`, height `z = h + (hor − row) × y / f`.
5. **Camera**: `camera 0,0,h 0,20,T` with `T = h + 20 × (hor − picture height / 2) / f`.
6. **Light**: shadow tip minus foot on the ground is `sx,sy`. Write `light from=-sx,-sy,HEIGHT` with the height of the object.

Example with 960 × 540 pixels, horizon 320, f = 270 / tan 21° = 703:

| Measured | Calculated |
| --- | --- |
| Head 293, feet 478, column 340 | h = 1.75 × 158 / 185 = 1.5, y = 6.67, x = −1.33 |
| Gate foot 392, pillar 494 to 534, top 225 | y = 14.65, width .83, height 3.5 |
| Tower foot 337, eaves 112 | front y = 62, middle about 66, height 21 |
| Shadow tip 565, 456 | x = .94, y = 7.75, so `from=-2.27,-1.08,1.75` |

```text
world Reading seed=11 far=2000
camera 0,0,1.5 0,20,2.92 fov=42
studio size=960,540 samples=48 bounces=2 denoise background=e3cdb4 sky=8fa6c0,f2d9b8,6b5a48 exposure=.2
light from=-2.27,-1.08,1.75 power=4 color=ffd09a angle=1
mat Grass 8a8a55 rough=1
mat Way b59d78 rough=1
mat Block a39684 rough=.9
mat Roof 8a4a38 rough=.8
mat Figure 55606e rough=.9
model Land at=0,0
  box Grass 0,150,-.1 900,700,.2
  loft Way -.68,4.8,0|1.96,4.8,0|1.96,4.8,.02|-.68,4.8,.02 .21,8.4,0|2.87,8.4,0|2.87,8.4,.02|.21,8.4,.02 1.15,14.7,0|3.75,14.7,0|3.75,14.7,.02|1.15,14.7,.02
end
model Person at=-1.33,6.67
  cone Figure 0,0,.75 .3 1.5 top=.12
  orb Figure 0,0,1.6 .13,.13,.15
end
model Gate at=2.46,15.05
  box Block -1.75,0,1.76 .83,.8,3.52 repeat=2 by=3.5,0,0
  box Roof -1.75,0,3.62 1.03,1,.21 repeat=2 by=3.5,0,0
  box Bark 0,0,3.13 2.8,.3,.37
end
model Tower at=-15,65.9
  cylinder Block 0,0,10.5 3.95 21
  cone Roof 0,0,23.6 4.95 5.2
end
```

Check with `--concept`: matching outlines turn white. The picture was made with `fov=39`, the scene uses 42, and they still agree. **A wrong `fov` only stretches the depth**, widths and heights stay right. Correct it with something of known depth, such as a square floor.

**Mistakes.** Near the horizon one pixel is much, at the tower 6 % of the distance. A foot row gives the **front** of a thing, its centre lies half its depth behind. All sizes wrong: the person was a child. The formulas are for level views: with 10° of tilt they are off by about 8 % at most, with 20° by 20 %.

**Cost.** 516. Keep this block-out as the frame and replace one block after the other.
