# TheoScript · Theo3D 1.5.0

[Reusable models and short reviews](library.md) · [Working source](../examples/library/workbench.ths) · [Reused in another scene](../examples/library/terrace.ths)

In the library edition, `param height 2` before the shapes in a `model` block declares a numeric default. Use `$height` in numeric positions. Mount `--library sun=examples/library/sun.thlib`, then `use sun:Beacon as=Lamp p.height=1.8 color.Enamel=397c89 at=0,0,0` after the world line. Each imported model has its own palette. `--unpack` embeds the definitions for editing without the external pack. For a concise report use `--review --brief`. The original two images and full report are still written.

[Patch notes in German](patchnotes-1.5.0.md) · [Source-token comparisons](results.md#135) · [Agent instructions](../AGENTS.md)

For [catalog commands, reusable prefabs, full-detail reviews and Godot staging](areas.md), run `theo spec areas`. Expand a starting point with `theo script examples/script/court.ths --unpack`. To [compare two installations](abgleich.md) use the project launcher. For a close inspection use `--review --focus ThLandmark`. Export the matching inspection scene with `--godot-stage` into another directory.

TheoScript defines an area in a UTF-8 `.ths` file. Named models and placement instructions compile into a self-contained [world v1](world.md). The same geometry checks, materials, level selection and export code run for both inputs. A script has no filesystem or subprocess commands.

The [brook study](../examples/script/brook.ths) shows [contact, spray, variation, light and automatic maps](nature.md). Run `theo spec nature` for compact syntax. [Techniques](techniques.md) has tested recipes for sails, cloth, ropes, snow, fur, mountains and for measuring a concept picture. The [local agent guide](lokal.md) includes a short German prompt.

## First run

Build from this checkout with `cargo build --release --locked`. Substitute `target/release/theo` for `theo` below, or `.\target\release\theo.exe` on Windows. The commands work from the repository root.

```sh
theo info --check
theo spec script
theo script examples/script/grove.ths --check
theo script examples/script/workshop.ths -o preview01 --preview --device auto
theo script examples/script/grove.ths -o game01 --godot-only
```

Look for `check.script = true`. Inspect `preview01/world.png` and open `preview01/world.glb` in a 3D tool. The [grove](../examples/script/grove.ths) uses terrain and clear corridors. The [workshop](../examples/script/workshop.ths) exercises compound geometry. For an agent start with [AGENTS.md](../AGENTS.md).

## Three lines to verify the installation

Save [allee.ths](../examples/script/allee.ths) with this content.

```text
world Allee seed=7
asset Tanne pine height=5
row Tanne 8 0,0,0 3,0,0
```

Run `theo script examples/script/allee.ths --check`. The output is one line.

```json
{"area":"Allee","instances":8,"models":1,"ok":true,"reused":0,"triangles":10496}
```

One five-metre pine model appears eight times along X, at 0, 3, 6, 9, 12, 15, 18 and 21 metres. The reuse counter counts models retained from a previous successful interactive build. For an actual model file use `theo script examples/script/allee.ths -o allee01` and open `allee01/world.glb`.

## Small scene

```text
world Walk seed=27 chunk=16
camera 6,-10,4 0,1,1.3 fov=40
studio {"size":[640,360],"samples":8,"bounces":1,"denoise":true}
light {"from":[-3,-4,5],"power":5,"color":"ffdfaf","angle":2}
mat Chalk c8b299 rough=.79 detail=stone
model Porch at=-2,0,0
  paving Chalk/Stone 4 3 1,1,.25
  arcade Chalk 2 2 1.5 tracery=true at=0,.4,0
  roof Copper 4.4 1.8 .86 at=-.2,0,3.38
end
asset Tree oak autumn=true height=4
trail Tree 4 -4,1,0 -4,5,0 3,6,0 jitter=.2 scale=.7,1
```

One command per line. A `#` starts a comment. Names use ASCII letters, digits, hyphens or underscores, up to 48 characters. They are case-sensitive. Use metres (or `unit cm`), degrees, a decimal point and Z up. `V` below means `x,y,z`, `P` means `x,y,z,radius`. Write lists with commas and no spaces. Booleans take `true`, `false`, `1` or `0`. Define materials and models before using them. Every model needs at least one placement.

## Shorter notation

These forms save source tokens. They build the same files as the long forms.

```text
world Walk seed=27
unit cm
camera 600,-1000,400 0,100,130 fov=40
studio size=640,360 samples=8 bounces=1 denoise
light from=-3,-4,5 power=5 color=ffdfaf angle=2
model Bench at=-200,0
  box Bark 0,0,45 180,40,8
  box Bark -70,0,20 8,36,42 repeat=2 by=140,0
end
row lamp 3 0,300 250,0
put rock 350,-120
```

* `unit cm` reads every length below its line in centimetres, `unit m` switches back. This covers positions, sizes, radii, guides, `spacing`, `jitter`, level distances, waterlines and the catalog options `radius`, `width` and `at` as well as the nominal width `scale` of a landmark. Angles, factors, counts, the direction `from`, powers, colours and all JSON values stay as they are. `chunk` and `far` on the world line are always metres. Whole centimetres are shorter than decimal metres. For a script made only of catalog commands stay with metres.
* A position may omit a height of 0. This applies to `put`, `row`, `grid`, `ring`, `trail`, `move`, `at=`, `by=`, `about=` and `shift=`. Shape centres, sizes and camera points always need three numbers.
* `put`, `row`, `grid`, `ring`, `trail` and `scatter` accept a [catalog prefab](areas.md#keep-the-parts-that-fit-the-reference), a [plant](areas.md#plants-and-fields) or an asset kind without a definition. The model then has the default settings and the name of its kind. `oak` and `gate` exist in both lists and give the prefab. Your own model of that name always takes precedence. Define a named `asset` or `prefab` for other settings.
* `studio` and `light` take plain settings as `key=value`. A bare `denoise` or `transparent` switches it on. `sky` lists the colours for zenith, horizon and ground. Nested settings like `film`, `bloom`, `atmosphere`, `spot` or `area` need JSON. Both forms can be used on separate lines.

## Scene

| Command | Meaning |
| --- | --- |
| `world NAME seed=1 chunk=32 far=1000` | First instruction. Seed is a 32-bit unsigned integer. Chunk and far distances are in metres. `origin=X,Y` is the place in a [larger world](world.md#several-areas-side-by-side) |
| `camera EYE TARGET fov=45` | Two vectors. The eye is also the position for choosing detail levels. |
| `unit cm` | Centimetres for all lengths below. See [shorter notation](#shorter-notation). |
| `model NAME unit=cm` | Centimetres only for the shapes inside this model. Placement options on the same line keep the unit of the scene. Stored [library models](library.md) use it. |
| `studio JSON` or `studio key=value` | One line of [look settings](render.md). Supply size, sky, lighting, atmosphere or postprocessing. Omit keys already set by another command. |
| `bounce 3 0,1,6,3,.32 sky=true` | Indirect depth and up to four sampling guides. See [light through an opening](nature.md#direct-light-through-an-opening). |
| `shaft V V POWER cone=5,16` | A shaped spotlight with volumetric scattering. Source, target, power. |
| `light JSON` or `light key=value` | Append one light. Use `theo spec light` for fields. |
| `ground first=-1,-1 grid=2,2 size=24 cells=24 base=.5 relief=1 plaza=0 collision=true` | Optional tiled terrain. Collision defaults to false. Accepts a raw ground object too. `cover=meadow` brings [soils, grass and `path` lines](world.md#grounds-with-soils-and-grass). |
| `mat NAME RRGGBB rough=.75 metal=0 smooth=40` | Optional `glow=R,G,B` in linear radiance. Add `detail=stone frequency=4 bump=.04 contrast=.25 variation=.2`, or `detail=wood age=.5` for [worked materials and traces of use](surfaces.md#patterns-and-traces-of-use). |
| `mat NAME RRGGBB RRGGBB texture=stone scale=2,2 texels=64 seed=1` | The second colour and texture option go together. Use `theo spec texture paint`. |
| `material NAME JSON` | One raw material for full control, e.g. [currents and transmission](water.md). Omit name and part selectors. |

Defaults are Stone, Bronze, Copper, Gold, Bark, Moss, Leaf, Iron, Water, Foam and Linen. Override a name once with `mat` or `material` at the start. Palette-aware commands accept a slash-separated list like `Stone/Stone/Chalk`. Repetition weights the selection.

## Models and placement

* `model ID` starts a group of shapes. `end` closes the group. `asset ID KIND` is a one-line recipe. Add `at=V` to either declaration to create one placement immediately. Without it, use a placement command below. Add `seed=N` for a fixed local seed.
* Both forms accept `colliders=N`, `lod=800@10,480@20`, `atlas=1024` and `bake=true`. The latter requires an atlas. See [baking](sculpt.md) for what a normal map can represent. Groups larger than 256 parts are split into linked prototypes. Automatic surface baking can split too. With other per-model options stay within 256 parts.
* `colliders=1 ramp=true` collides as one slope that rises along +Y, for stairs. `ramp=wind` is the same for a step of winding stairs whose axis is the origin of the model, both ends point at it. `colliders=N hull=true` collides in Godot with the convex hull of each group instead of its box, for slanted slabs. `zone HOUSE NAME x,y,z W,D,H yaw=0` marks a named place, a `Marker3D` below `Rooms/HOUSE` in Godot. `sides=12` at its end says that the place is round. `building` writes both by itself.
* `variants=3` builds a seeded family. Place it at least three times. `bake=auto` selects embedded colour, roughness, metallic and tangent normal maps. The atlas defaults to 512. See [the options and limits](nature.md).
* Kinds are `pine height=6 tiers=6 snow=false`, `oak height=5 branches=8 autumn=false`, `rock size=1.4 moss=false`, `grass height=.45 blades=18 flowers=false` and building modules `house wall window gate corner tower roof` with `span`, `height` and `thickness`. The recipe limits still apply.
* Plants are asset kinds too, from `bush` and `fern` to `palm` and `corn`, with `height season=summer detail=1` and for some `form` and `color`. See [plants and fields](areas.md#plants-and-fields).
* `program ID SOURCE` wraps a short modelling program. `proto ID JSON` accepts a raw world prototype without its id. Both require subsequent placement.

| Command | Placement |
| --- | --- |
| `put ID V` | One copy. Supports `yaw=0 scale=1 snap=false spacing=0`, also on an inline placement. |
| `row ID N START STEP turn=0` | N copies at regular vector increments. Optional rotation increment in degrees. |
| `put ID right=OTHER gap=.1` | One copy beside another, without a position. Also `left`, `front`, `behind`, `on` and `under`. See [beside another copy](#beside-another-copy). |
| `grid ID NX,NY START STEPX,STEPY` | NX by NY copies in one plane, X first. With `center=true` START is the middle. Same options as `put`. |
| `ring ID N CENTER RADIUS from=0 arc=360` | N copies on a circle, each with its front (-Y) towards the middle. `yaw=180` turns them outwards. Angles are counter-clockwise from +X. A full circle has N equal gaps, a smaller `arc` starts and ends with a copy. A negative one runs clockwise. |
| `repeat N by=V turn=0 about=0,0` ... `end` | Repeats the placements up to `end`. See [repeat a group](#repeat-a-group). |
| `field V WIDTH,LENGTH crop=wheat yaw=0` | A ploughed field with rows of plants. See [plants and fields](areas.md#plants-and-fields). |
| `trail ID N V V ... jitter=0` | N positions at equal arc lengths, endpoints included. A single copy sits at half length. Local X follows the path. Jitter is a lateral distance. |
| `scatter ID N xmin,ymin,xmax,ymax` | Reproducible scatter. Optional `z=0`, `exclude=xmin,ymin,xmax,ymax` and `spacing=0`. `groves=40` gathers the copies in woods of about 40 m with open land between them, on the ground by itself, the same woods for every line of a scene. On a [landscape with a `kind`](areas.md#desert-swamp-coast-and-volcano) `where=flat` and other words pick the place. Trees of lines with either word keep a distance that suits their crowns, also from trees, boulders and fences of other lines. If there is not enough room, `places` in the answer tells how many copies stand and why. |
| `clear xmin,ymin,xmax,ymax` | Reserve a rectangle for all following scatter commands. Explicit rows, trails and individual placements can cross it. |
| `village NAME houses=20` · `town NAME` | A whole place with streets, houses and market. See [villages and towns](areas.md#villages-and-towns). |
| `site NAME KIND V W,D` · `fits ID PLACES` | What an open place is, and where a model belongs. See [places and what belongs there](#places-and-what-belongs-there). |
| `marks start enemies=8 ...` · `mark NAME KIND V` | Places and patrols for a game. See [marks for the game](#marks-for-the-game). |
| `plan room W,D,H` · `gauge ID door` | Planned size of the space and of known things, measured in every receipt. See [plan the space first](areas.md#plan-the-space-first). |
| `avoid x,y x,y ... width=2` | Keep all scatter and the grass of the ground off a line. |
| `crumble 0..1 seed=1 at=V yaw=0` ... `crumble off` | Everything placed between both lines becomes a ruin. `at` is its floor. From .3 on its flames are out, `lit=true` keeps them. The same line again goes on with the same ruin. [`ruin=`](areas.md#ruins) of a hall or building writes these lines. |
| `move ID INDEX V turn=0 factor=1` | Shift a previous placement by V. Index counts copies of ID from 1, before chunk sorting. Optionally add yaw and multiply scale. |

Trail and scatter accept `seed`, `snap`, `spacing`, and single values or increasing ranges for `scale` and `yaw`. Scatter also accepts a range for `z`. With `snap=true` Z is the offset above terrain. A positive spacing reserves the centre for subsequent scatter, with the larger of the two radii used as minimum XY distance. This is a centre test. Check the actual footprint and collisions after manual placements and moves.

### Parts that move and burn

A line `usable` in a model says what a player can do with it. The shapes below a `turn`, `slide`, `lamp` or `flame` line belong to it, up to the next one.

```text
mat Wood 7a5636 detail=wood
model Trunk colliders=1
 box Wood 0,0,.2 .8,.5,.4
 cut 0,0,.26 .7,.4,.3
 usable turn at=0,.25,.4 axis=1,0,0 angle=-100 as=chest
 box Wood 0,0,.45 .8,.5,.1
end
put Trunk 0,0,0
```

| Line | Meaning |
| --- | --- |
| `usable turn at=V` | Turns around a line through that point. `axis=0,0,1`, `angle=90` in degrees, counter-clockwise around the axis, `time=.8` seconds |
| `usable slide by=V` | Moves this far, `time=.8` |
| `usable lamp` | Glowing parts that turn dark when the lamp is off. The `glow` lines of the model go with it |
| `usable flame` | Parts that disappear when the fire is out |
| `usable fixed` | The following shapes stand still again |
| `usable sit at=V yaw=0` `usable lie at=V yaw=0` | A place for a person, who looks along -Y. Lying, the feet point there |

Draw the model closed. `as=NAME` tells the game what it is, `colliders=1` is the number of boxes that move along. A `cut` only reaches shapes since the last of these lines, so a lid is hollowed without its chest. A model takes 16 such lines. The [check](check.md) opens every part and reports `door` if it hits something or closes the way.

### Beside another copy

Theo measures both models, so no position has to be calculated.

```text
put Table 2,1 yaw=30
put Lamp on=Table shift=.3,0
put Crate right=Table gap=.1
put Crate right=Crate gap=.1
put Crate on=Crate:1 yaw=15
```

* `right` is +X, `left` -X, `front` -Y, `behind` +Y, `on` +Z and `under` -Z, along the axes of the other copy including its yaw. The front of catalog models is -Y.
* `Crate` means the copy placed last, `Crate:2` the second one, counted as in `move`. Place it before you refer to it.
* The new copy takes over the yaw of the other one, `yaw=` turns it further. Scale is its own. Beside a copy it stands on the same base height, above it on the highest point. It is centred on the other directions.
* `gap` is the free distance between the two outer bounds. A negative one overlaps. `shift=x,y,z` then moves the copy along the same axes.
* Beside a copy with `snap=true` the new one stands on the terrain too. `snap=false` keeps it level with the other instead. `on` and `under` follow the other copy. These two and `snap=false` need the `ground` line above them.
* The position is fixed at this line. A later `move` of the other copy does not take it along.

### Places and what belongs there

```text
site Cemetery graveyard 20,-8 18,12 yaw=30
fits Cauldron kitchen,store
fits Statue anywhere
row Grave 5 14,-8 3,0 snap=true
put Grave 1,1 in=Study odd=true
```

These words change no model and no export. The [check](check.md#things-in-odd-places) reads them to tell a gravestone in a graveyard from one in a bedroom.

* `site NAME KIND x,y W,D yaw=0` names an open place around its middle. Kinds are `graveyard`, `garden`, `market`, `farm`, `harbour`, `camp`, `forest` and `yard`. It is no room, so nobody looks for a roof or lamps there. Where two overlap the smaller one counts. The kind `village` goes around a whole place with other sites in it: `marks` puts no enemies, camps and treasures there.
* `fits NAME PLACES` says where a model belongs and replaces the usual rule for it. PLACES is a list with commas of `anywhere`, `inside`, `outside`, the kinds of a site, and the kinds of rooms `tavern`, `kitchen`, `bedroom`, `dormitory`, `dining`, `living`, `study`, `library`, `store`, `treasury`, `throne`, `guard`, `workshop`, `bath`, `church`, `crypt`, `shrine`, `cells`, `barn`, `greenhouse` and `cave`. NAME is a model of the script or a word of the catalog, above or below this line.
* `odd=true` on `put`, `row`, `grid`, `ring`, `trail`, `scatter` or beside `at=` means that the copies of this line stand there on purpose.

### Marks for the game

```text
marks start enemies=8 camps=1 treasures=5 points=3 rests=2 routes=4 seed=3
marks enemies=2 treasures=1 in=Cellar
mark Boss enemy 0,3 in=Throne yaw=180
mark Watch route 20,4 26,4 26,12 closed=true
```

`marks` looks for good places in the finished area: where the player starts, enemies wait, treasures lie, and so on. A person of the [check](check.md) reaches every one of them, stands dry and level and touches nothing. The receipt lists them under `marks`, a [Godot export](world.md#marks-and-patrols) holds them as nodes and `--review` draws them into `marks.png`, with `marks_2.png` and so on for the other storeys of a building. Lava is bright orange in these plans, and smoke is left out. Without these words nothing changes.

| Word on `marks` | What it finds |
| --- | --- |
| `start` | One place at the end of a path, near the camera, at the mouth of a cave or before a house, looking at the area. |
| `enemies=N` | Never in sight of the start or close to it, never on a `market`. Guard rooms, crypts, camps and the edge of a path come first, homes last. |
| `camps=N` | Free level ground for a fire with three enemies around it. These count as `enemies`. |
| `treasures=N` | Hidden: at the goal of a dungeon, far away, in corners and dead ends, in treasuries, cellars and upper floors. |
| `points=N` | Things to look at: each `site`, throne rooms, churches and places with a wide view. |
| `rests=N` | Sheltered places near a path or in a tavern, away from enemies. |
| `routes=N` | Patrols of the enemies: around a camp or building, along a path, through the rooms of a house or on a round. |

| Option | Meaning |
| --- | --- |
| `seed=1` | Another choice. The same script always finds the same places. |
| `in=NAME` | Only in this room (`House/Room` if two share a name), building, hall, cave or `site`. Then a market, a home or a village can have enemies too. |
| `area=x0,y0,x1,y1` | Only in this rectangle. |
| `away=METRES` | Way of the enemies from the start at least. Then they may stand in its sight. |
| `apart=METRES` | Distance between two of a kind. By default as far as the part of the area allows. |

* In a building with rooms and corridors enemies spread first: each room gets one before any gets a second, rooms come before corridors, and all pieces of one corridor count as one place. The entrance stays calm, large rooms and those near the goal get more. The first treasure lies at the goal, the farthest large room, the others in side rooms and dead ends, at most one in a corridor. Routes lead from room to room, each through another part. In a village the houses take turns in the same way.
* People live in peace in a `village` or `town`: no enemies, camps, treasures and routes between or in its houses or on its fields, only the start, points and rests. `in=NAME` with the name of the village asks for them.
* Several `marks` lines work one after the other and keep off each other's places. A number counts what `mark` lines of the author already give this part of the area, so `enemies=8` with two of your own finds six.
* `mark NAME KIND x,y` sets a single one. KIND is `start`, `camp`, `enemy`, `treasure`, `point` or `rest`. Without a height it stands on the ground or floor, `x,y,z` puts it elsewhere, such as on a table. With `in=` the position counts from the middle of that room. `yaw=` turns the front, as for a model.
* `mark NAME route x,y x,y ...` is a patrol through these points, there and back or with `closed=true` around. Theo finds the way between them past walls and furniture.
* Each mark has a `difficulty` from 0 to 1, the length of the way from the start compared to the longest one. The goal of a building with many rooms counts as its farthest place.
* When fewer places fit than you ask for, or nobody reaches a mark of yours, the check says so with `why: "mark"`.

### Repeat a group

```text
repeat 3 by=2.5,0
  put Table 0,0
  ring Chair 4 0,0 .9
  put Jug on=Table
end
repeat 12 by=0,0,.18 turn=30
  put Step 0,0
end
```

The first pass runs as written. Each further copy of the group is shifted by `by` once more and turned by `turn` around the vertical axis at `about`. The second block is a spiral staircase. Blocks can contain other blocks. Models defined inside are made once. `move` runs once, on the first pass. Everything placed inside is copied, also by `trail` and `scatter`. Copies count for `Crate:2` and `move` one group after the other. Variants are drawn anew, relations inside the group keep their gap. Scene commands such as `light`, `clear` or `hall` belong outside. For repeated shapes inside a model use `repeat=N by=V` on the shape. [The market](../examples/script/market.ths) uses all of these.

## Shapes

All shape commands except `part` accept `scale=1 rot=0,0,0 at=0,0,0` in that order of application, `repeat=N by=V spin=DEGREES` and `seed=N`. Repetition builds parts inside a model. Reuse an entire named model via placement for cheaper repeated geometry. `M` stands for one material, `A` for a palette.

| Shape | Geometry and useful options |
| --- | --- |
| `box M CENTER SIZE` | Two vectors. Optional `angle=V` before group transforms. |
| `orb M CENTER RADII` · `ico M CENTER RADII` | Ellipsoids. Use `sides` or `level` respectively. |
| `cut CENTER SIZE` | Takes a box out of all shapes above it in the same model, for example a floor around a stair. Optional `angle=V`. The faces of the cut are closed. Leaves, ropes, cloth and flowing water stay whole. |
| `cylinder M CENTER R H` · `cone M CENTER R H top=0` | Local Z axis. Optional `sides` and `angle`. |
| `hoop M CENTER MAJOR MINOR` | Torus in XY. |
| `beam M START END WIDTH DEPTH` | Rectangular beam between points. |
| `tube M P P ...` | Sweep. Options `steps`, `sides`, `flute`, `twist`. For sharp turns try `steps=1`. |
| `lathe M CENTER radius,z radius,z ...` | Closed section around local Z. Radii must be positive. |
| `loft M x,y,z\|x,y,z\|... ...` | Equal rings with `caps=fan`, `strip` or `closed`. Use a literal pipe between vertices of one ring. |
| `part M JSON` | One raw v1 part with shape and optional operations, without an id. |
| `paving A NX NY width,step,thickness` | Positive X and Y, top near Z=0. Options `joint chip stagger wear`. `wall` turns courses upward along Z, facing −Y. |
| `stairs A N WIDTH TREAD` | Ascent along +Y. Options `rise=.165 bend=0 rail=none height=.9 post=.09 every=2 base=.25 trim=M`. Positive bend curves right. Rails can be left, right or both. Add `litter=Leaf/Moss leaves=7` for scattered leaves per step. |
| `arcade A N SPAN SHAFT` · `bridge A N SPAN SHAFT` | Bays along +X, face −Y. Options `rise depth pier rim point stones trim glass tracery open rail sides`. Point 0 gives a round arch. |
| `roof A LENGTH SPAN RISE` | Tiles along X, rising toward +Y. Options `cols rows trim gable`. |
| `root A P P ...` · `branch A P P ...` | First material for the core. Options `ribs grain fibres moss twist sides steps flute forks floor flatten reach around`. Branches omit additional ribs by default. |
| `fern A HEIGHT` · `ivy A P P ...` | Options `stem fronds pairs` for fern, `stem leaves size` for ivy. |
| `cavern A W,D,H` · `gorge A W,D,H` · `ridge A W,D,H` | Rock around a free space, with materials `shell/floor/stones`. The settings are those of [`cave` and `canyon`](areas.md#large-spaces-in-one-line). `ridge` is a ring of mountains with `band` for its width, `sink` below the ground and `rough`. `cells=1..16` faces per panel edge. |
| `downs A W,D,H` | Soft hills around a ground of W × D, up to H high, that begin with a steep bank. `reach` is their width, `foot=0/.5/1` the height of the ground at equal steps along its edge from the corner −X −Y, `cells` and `rings` the fineness. |
| `barrier PART KIND A L,T,H` | One piece of [a wall or fence](areas.md#walls-and-fences-in-one-line) along +X: `run`, `corner`, `end`, `pier`, `post`, `leaf`, `drum` or `heap`. The scene line `barrier x,y x,y ...` places them, `--unpack` shows them. |
| `leaf M START END WIDTH normal=0,0,1` · `boulder A RADII` | Folded leaf or rock. Rock accepts `wear sides layers`. |
| `brook M P P ...` · `fall M P P ...` | Fourth component is **full width**. Brook runs along the ground. Fall spans X. Options `steps across depth waves foamlines foamwidth foam flecks broken`. Add `bank edge stones radius rocks impact` on brooks or `streams splash` on falls. Use water materials explicitly for refraction. |
| `bell M R H` | Hollow bell with mouth at Z=0, crown above. Options `sides trim thickness motifs clapper crack waist filigree`. Crack is a seam angle in degrees. Try `waist=.15 filigree=Bronze` for curvature and leaf veins. |
| `rope A P P ...` · `lantern M HEIGHT` | Options `turns strands` for the cord, `trim ribs` for the lantern. Add a light independently of any emission. |
| `cloth M WIDTH LENGTH` · `banner M WIDTH LENGTH` | Hang from the top centre. Options `folds wind sag flare notch fray trim`. |
| `robe M x,y,z,rx,ry x,y,z,rx,ry ...` | Elliptical sections from hem to top in increasing Z. Options `pleat drift folds trim`. |
| `spray A N HALF_EXTENTS RADII` | Small irregular clusters with optional `tilt sides`. |

## Figures from Anima

```text
unit cm
actor Mage at=100,300 clip=Stroll
walk Mage to=100,-200 seconds=5
```

```powershell
theo script square.ths --actor Mage=Mage.glb --anima-runtime C:/Anima/anima.mjs -o Square
```

`world.glb` then contains the environment and the animated figure. Views and previews show the environment only. The figure faces its path, or `-Y` without one. `walk` is a straight line at one height and 0.05 to 2.2 m/s, `to=x,y` keeps the height of `at`. `cast Mage frost` may end the sequence and needs a suitable rig with a staff. Without `walk` and `cast` the figure stands in a loop. Two figures require `duel`.

This needs Node.js 22.12 or newer and an Anima runtime, by default `anima.mjs` beside the executable. Figures with their own `walk` and `idle` clips from Anima keep them, others receive the movement of an Anima ranger. Keep the path clear, there are no obstacle checks for a single figure. Check `script_features.actor_moves` in `theo info --check` first.

### Figures in Godot

```powershell
theo script square.ths --actor Mage=Mage.glb --anima-runtime C:/Anima/anima.mjs -o MyGame/square --godot-only
```

The folder may lie directly inside a Godot 4 project. It holds `world.tscn`, `world.gd`, `library.glb`, `actors.glb` and `actors.gd`. Keep them together and place `world.tscn` in your scene. No plugin or engine change is needed, so your own Godot build works as well. `--godot-stage` adds lights and a camera for a first look, `--godot` writes these files beside the full export. With `--delta` every revision contains the figures again.

The node `Actors` plays the clip as soon as the scene starts. Switch `autoplay` off to start it with `restart()`. A figure from Anima with its own `idle` clip stands at its destination afterwards and its node has moved there. Other figures hold their last pose, and their node stays at the start. `finished` reports the end.

```gdscript
@onready var actors = $TheoWorld/Actors

func _ready() -> void:
	await actors.finished
	var mage: Node3D = actors.figure("Mage")
	actors.player.play("walk")  # Any clip of the file. The figure faces mage.basis.z.
```

Figures have no collision shape. All figures share one `player`. The export has no visible spell for a single `cast`, a duel includes its bolts. Check `script_features.actor_godot` before relying on this, and use an Anima runtime of the same date or newer.

## Check, edit and export

Use `--draft` with `--check`, `--review` or `--preview` to skip automatic surface baking while blocking out a scene. Repeat without it before delivery. Add `--meshopt` for [lossless GLB transport](meshopt.md) in a separate full export. Godot presets always write compatible uncompressed buffers.

Use `--check` for a full geometry build and studio validation in memory. Rendering checks the chosen device and its own ray budget. A large GPU scene can pass validation yet need fewer samples for CPU or auto mode. A failure returns a JSON reason and, where available, a source line or model. `--expand` returns the world v1 JSON on stdout. Studio lighting is separate. Use the normal export to save both `source.json` and `studio.json` when a studio was set. `--stats` adds times in microseconds. The full command also writes `source.ths`, `world.json`, placements, a mesh library and both full and distance-selected GLBs. `--preview` adds PNGs, with `--look FILE` as a studio override.

### Hints

Every receipt, including `--check`, lists small modelling slips under `hints`. They are advice. They never fail a build and never change an exported file. Findings about rooms, ways, holes and light come first, see [check a finished area](check.md).

```json
{"model":"Table","line":4,"near":5,"why":"gap","gap":[0,0,-1.5]}
```

* `gap`: the part of `line` has no contact and floats close to `near`, or two built parts on the ground leave a narrow slit. `gap` is the offset that closes it, in the length unit of the model.
* `unattached`: more than half of an `ivy` stem hangs beside its wall. `free` is that share, `gap` the way to the closest surface.
* `through`: a `root`, `branch` or `ivy` enters a solid, vanishes in it and comes out again. `at` is the middle of the hidden stretch. Growing out of a stone or over it is fine. Try `around=auto` or move a guide.

A missing `near` means that the closest part belongs to another model. Placed neighbours count as support, so a rope may end at the post of another model. Pieces that float far from everything, planks with equal joints, loose stones and catalog prefabs are not reported. Repeated copies appear once with a `count`. A receipt shows up to 12 entries and the full number in `hints_total`. `hints_unchecked` names models with too much overlapping detail for the bounded search. The images remain the final check.

```sh
theo script examples/script/grove.ths -i --godot-only --delta -o edits01
```

Send one JSON object per line, then EOF.

```jsonl
{"append":"move Marker 1 0.1,0,0"}
{"replace":["523323","328aad"]}
```

The initial output is `0000`. Only successful edits advance the counter. `replace` requires one unique hit. `source` replaces the whole script with a string. Failure preserves the previous model cache and source. An interactive run retains one successful revision in memory. It still validates each edited program. A change to a material, recipe, geometry, bake option or terrain invalidates the corresponding models. Unchanged models at the same indices share compiled meshes. Ground tiles, rooms, far models and checks far from the edit stay as well. The output equals a fresh export of the same script.

Each export needs a fresh target and an existing parent. With `--godot-only` import `world.tscn`, `world.gd` and `library.glb` together. With `--delta`, start from revision 0000 and overlay each later revision in order. A delta may contain only `world.tscn`. For a final standalone folder rerun from the latest saved source without `--delta`. Retain the initial script and edits yourself when using the three-file mode. The game supplies its own lighting, camera, shaders, gameplay and navigation.

Use `theo info` for the current engine budgets. They apply after expansion, including generated models and tiles. The main caps are 4,096 prototypes, 200,000 placements, eight million stored triangles and 128 MiB of expanded source. When a group grows, prefer reusable placements, then separate independently loaded areas if needed.
