# From a concept to an inspectable area

For your own components see [sharing model libraries](library.md). The operator can supply `--library kit=FILE.thlib`. Use `use kit:Name as=LocalName` to load a definition by name. Add placements as usual. Keep using the same library snapshot while reviewing, editing and exporting. A pack of model recipes is separate from the baked Godot file `library.glb`.

Theo 1.4.3 expands short instructions to ordinary [TheoScript](theoscript.md). The same native compiler handles both forms. The catalog is compiled into the binary. A script cannot import files or run programs. Use Codex or Claude to interpret the artwork, select dimensions, edit the model and inspect the resulting pictures. No local language model or service is required.

## Try it in a fresh checkout

Use Python 3.10+ and a native Rust toolchain with Cargo 1.85+ and a linker. The first build needs the locked Cargo dependencies. From the project root run the following commands. Give each output a fresh name.

```sh
python tools/theo.py doctor -o calibration
python tools/theo.py spec areas
python tools/theo.py script examples/script/court.ths --check --draft
python tools/theo.py script examples/script/court.ths -o review01 --review --focus ThLandmark --device auto
```

Open `review01/world.png` and `review01/angle.png`. Compare both against the concept. Run `python tools/theo.py path` for the native executable to use directly during frequent edits. `python tools/theo.py --cpu-only doctor` builds a separate CPU-only copy. Each build uses this checkout's own target directory. `theo info --check` on the selected binary must report `check.areas` and `contracts.areas = 1`. The Rust-only path in [AGENTS.md](../AGENTS.md) works without Python. On 1.4.3, `python tools/theo.py doctor -o comparison --against docs/1.4.3/doctor.json` compares against a [CPU reference](1.4.3/doctor.json). See [both](1.3.5/world.png) [views](1.3.5/angle.png).

## Plan the space first

A picture has no scale. The same hall can be a chamber or a cathedral, and an agent easily builds it too small. Write down the size **before** modelling, then let Theo measure what was built.

1. Decide whether the picture shows a `room` (walls, usually a ceiling) or an `area` (open land, a street, a valley).
2. Look for things of known size and compare in the picture. A door is about 2.1 m high, a step 0.17 m, a railing 1 m, a person 1.75 m. Count repeated bays, steps or storeys. A row of ten bays, each as wide as two doors, is about 20 m long.
3. Find the horizon. It crosses every object at the height of the camera. A horizon at chest height of the people means a camera near 1.3 m. A low camera and a wide `fov` make a space feel large.
4. Note where the foreground, the middle and the background end.
5. The result stays an estimate. If two sizes fit equally well, for example 20 or 60 m, **ask the user** before building.

These lines go below the `world` line. The gauges name models that the script places.

```text
plan room 24,60,18 eye=1.7 layers=12,30
gauge Door door
gauge Stair step count=12
gauge Statue height=6
```

| Line | Meaning |
| --- | --- |
| `plan room W,D,H` | Free space between the walls and up to the ceiling. Once per script. |
| `plan area W,D` or `W,D,H` | Ground to be covered. The optional height is that of the tallest thing. |
| `at=0,0,0 yaw=0` | Centre of the floor and rotation. Width runs along X, depth along Y before the rotation. |
| `eye=1.7` | Height of the camera above the ground. |
| `layers=12,30` | Distances from the camera at which the foreground and the middle end. Each named layer must then show something. |
| `gauge MODEL KIND` | Expected height of a placed model. Kinds are `person door gate window storey step railing table chair bench stool barrel crate horse`. `count=12` divides the height, for example by the number of steps. |
| `gauge MODEL height=6 width=2 depth=2` | Your own numbers with 15 % tolerance, for anything unusual. |

Every receipt, also with `--check --draft`, then contains `plan`. Lengths use the unit of the script.

| Field | Meaning |
| --- | --- |
| `built` | Measured width, depth and height. In a room rays run from the middle to the walls, past columns and furniture. `null` stands for an open side. A wall missing behind the camera is fine, the room then ends with its floor. |
| `content` | Of an area, the part that holds nine tenths of everything higher than half a metre. |
| `layers` | Percent of the main view covered by things in the foreground, middle and background. Bare terrain and sky do not count. |
| `eye` | Camera height above the ground. |
| `issues` | `width`, `depth`, `height` and `eye` differ by more than a quarter to a third. `open` lists missing sides. `crowded` means that things fill less than 60 % of an area. `empty` names a layer below 1 % of the picture. `gauge` names the model. `no_room` finds no free space at the centre, `behind_camera` a camera that looks away. |

`--review` adds the issue `plan_mismatch` and three pictures. `scale.png` is the main view with figures of 1.8 m and their distance, `plan.png` the floor plan in metres with the planned (orange) and the built outline (blue), and `eye.png` a view from standing height inside. Look at them next to the concept. The figures appear in these pictures only, never in an export.

The check knows sizes, not taste. It cannot tell whether the plan itself fits the picture, and figures from Anima are not measured. `--expand` drops the plan, since world v1 has no field for it. `--unpack` keeps it.

## Seven lines for the first pass

[The courtyard](../examples/script/court.ths) uses the complete shorthand. These are starting dimensions and compositions. They do not reconstruct an arbitrary reference automatically.

```text
world Glockenhof seed=1907
biome ancient_forest autumn
landmark fallen_bell scale=12
settlement gothic_ruins density=.7
river mountain width=4 waterfalls=3
decorate moss roots leaves debris
lighting golden_morning
```

[The mountain pass](../examples/script/pass.ths) uses a winter palette, fir trees, a village, a spire and a different camera. It combines `quality standard` with a custom window material and hand-made snowdrifts to illustrate how to refine one part of a preset. For a smaller study try [one bell, a root and a lamp](../examples/script/study.ths).

| Line after `world` | Settings and effect |
| --- | --- |
| `quality hero` | Default for the catalog. `standard` uses smaller atlases and fewer details. `blockout` is for early layout. Put this once, before the first catalog command. Ordinary hand-written shapes keep their own settings. |
| `biome ancient_forest autumn` | Also `alpine` and `heath`. Seasons `summer`, `autumn` (default), `winter`. Changes the foliage palette and the fir snow layer. `density=.1..2`, `radius=24..100` metres. Generates tiled ground with collision, a central plaza and a ring of vegetation. Use `ground` instead for custom terrain. |
| `landmark fallen_bell scale=12` | Also `gate`, `spire`, `oak`. Here `scale` is a nominal width in metres (0.1–100). The bell uses its mouth diameter. Use `at=x,y,z` and `yaw=degrees` to move it. Default model `ThLandmark`. Give additional landmarks unique names with `id=East`. |
| `settlement gothic_ruins density=.7` | Also `village`. Density .1–1 selects the number of bays or houses and supporting structures. Includes repeated paving, lamps and a central walk. |
| `river mountain width=4 waterfalls=3` | Also `stream`. Width 0.7–8 metres, 0–5 drops. Use `at=V` and `yaw=degrees` to change course. The intake lies along local +Y. Its short form builds the stepped stone weir, broken cascades, surface wakes, deposits and bank rocks. |
| `decorate moss roots leaves debris` | Choose any nonempty subset, with optional `density=.1..2`. Reserves space from heavy central scatter. The layout assumes the default walk. Use `clear`, `trail` and `move` or edit the expanded form for other routes. |
| `lighting golden_morning` | Also `overcast`, `blue_hour`, `desert_sun`, `swamp_mist`, `sea_breeze` or `ash_glow`. Optional `size=1280,720 samples=32 exposure=0 sun=2.5 mist=.006 shaft=true`. Add your own `camera EYE TARGET fov=42` for framing. These settings are native to Theo. |
| `prefab Post lamp at=0,0,0` | Named model, same options as `model`, including `variants`, `seed`, `lod`, `colliders`, `atlas` and `bake`. Here the placement `scale` is a multiplier. Omit `at` to reuse with `put`, `row`, `grid`, `ring`, `trail` or `scatter`. |

Use each environmental command at most once. `prefab`, `hall`, `cave`, `canyon` and named `landmark` are repeatable. Keep unrelated names outside the `Th` prefix. The default palette uses `ThStone`, `ThCut`, `ThSlate`, `ThPaver`, `ThTile`, `ThPatina`, `ThGilt`, `ThTimber`, `ThBark`, `ThRidge`, `ThFir`, `ThPine`, `ThSnow`, `ThMoss`, `ThGlass`, `ThEmber`, `ThDye`, `ThWater`, `ThLeaf`, `ThSun` and `ThRust`. Define a custom `mat` or `material` before the first geometry shorthand to replace a default. In the stage export `ThWater` with transmission opts into the current shader.

## Large spaces in one line

Four commands build a whole space in the size you name. They fill the gap between a planned size and the first wall, and every other value has a default.

```text
world Hall seed=1907
plan room 24,60,18 eye=1.7
hall 24,60,18 columns=8 windows=tall
lighting golden_morning shaft=false
```

![A columned hall, a cave, a canyon and a valley, each built from one line](atelier/spaces.png)

| Line | Settings and effect |
| --- | --- |
| `hall W,D,H` | [`style=`](#one-word-for-the-character) for its character, eleven to choose from. Free size between the walls and up to the ceiling. `columns=8` in **each** of two rows. `windows=tall\|high\|none`, `arch=round\|pointed\|flat`, `roof=beams\|vault\|flat\|open`, `doors=0..2`, `glass=true`, `lamps=0..4`. With a vault, `H` is the crown. |
| `cave W,D,H` | `rough=0..1`, `openings=0..4` (near, far, right, left), `mouth` and `clear` for their width and height, `passage` for their length, `pillars=0..8`, `drops=0..30` hanging stones, `stones=0..24` at the walls, `lamps=0..4`. |
| `canyon W,D,H` | `W` is the way at the bottom. `bends=0..12`, `sway` for their width, `slope=0..1.5` how far the walls lean back, `ledges=0..12`, `rough=0..1`, `stones=0..48`. Both ends are open. |
| `landscape W,D` | Ground with collision for open country. `relief` for hills, `edge=mountains\|hills\|open` with `height`, `cover=fir\|oak\|none` or a forest of modelled trees with `cover=spruce\|pines\|leafy\|mixed`, which stands in groups with open land between them and, with `edge=hills`, goes on over soft hills around the ground, `density=0..3`, `clearing` for a flat middle. A lane along Y stays free. Once per script, instead of `biome` or `ground`. [`kind=`](#desert-swamp-coast-and-volcano) makes a desert, swamp, coast or volcano of it. |

The entrance lies towards -Y, the floor at height 0. `hall`, `cave` and `canyon` accept `at=x,y,z yaw=degrees`, and `id=East` for a second one. [The canyon with a cave behind it](../examples/script/gorge.ths) joins two of them. All lengths follow `unit cm`. Without your own `camera` the first space puts one at its entrance at eye height. Several spaces share six lamps by default. `lamps=N` sets the number for one of them.

### One word for the character

`style=` changes materials, shapes and defaults of a `hall` together. Width, depth and height stay free as named, and explicit options win.

| `hall … style=` | Walls, columns and ceiling | Defaults |
| --- | --- | --- |
| `stone` | Smooth walls with round arches, the hall above | no columns |
| `castle` | Rough courses and lancets in deep splays, round piers below pointed arches, oak beams on corbels, banners, chandeliers. `roof=open` adds battlements | `arch=pointed roof=beams windows=tall` |
| `temple` | Marble with niches and urns, fluted columns, entablature, coffers, a low dais at the far end unless `doors=2` | `arch=round roof=beams windows=none` |
| `industrial` | Brick and concrete, steel columns, wide windows in small panes, trusses below folded sheets, pipes and a duct, a sliding gate | `arch=flat roof=beams windows=tall` |
| `timber` | Boards on a stone sill, posts with curved braces, plank floor, king post trusses | `arch=flat roof=pitched windows=tall` |
| `elven` | Slender trunks that part into curved ribs like tree crowns, windows with branches between braided stems, leaf capitals, vines, a floor of leaf-shaped slabs, lamps like seed pods | `arch=pointed roof=vault windows=tall` |
| `dwarven` | Chamfered piers with stepped capitals, riveted bronze and ember panels, corbelled fire niches, a stepped ceiling, a runner of nested diamonds, a great hearth at a closed end | `arch=flat roof=beams windows=none` |
| `desert` | Thick clay walls with deep arched recesses, pierced screens, star tiles at the foot, paired twisted columns below lobed arches in two colours, round painted beams, brass lanterns. `roof=flat` brings a star-shaped net, `roof=open` stepped merlons | `arch=round roof=beams windows=high` |
| `station` | Off-white plates with chamfered corners over dark joints, bulkhead rings with strips of light, wide chamfered windows or lit niches, gratings in the floor, a control wall with screens around the far hatch. `arch=round` gives portholes, `roof=beams` shows ducts and pipes | `arch=flat roof=flat windows=tall` |
| `nordic` | Dark staves between round posts with carved ribbons, ribs like those of a ship, beast heads, shields and weavings, benches, embers along the middle, a high seat at a closed end | `arch=round roof=pitched windows=high` |
| `underworld` | Basalt shards above beds of embers, thorny piers and ribs that close like claws, glowing cracks, cages with cold flames, a throne of blades at a closed end | `arch=pointed roof=vault windows=none` |

`roof=beams` is the usual ceiling of the style and lies above the named height, `roof=pitched` works in every style but `stone` and rises further. Every style but `stone` brings two rows of columns from a width of 9 m (`temple`, `elven`, `desert`), 10 m (`dwarven`, `underworld`), 11 m (`timber`), 12 m (`castle`), 16 m (`station`, `nordic`) or 18 m (`industrial`), if the room is at least a fifth as high as wide. `columns=0` leaves them out. `quality blockout` keeps the masses without joints and small parts. Outside, a single hall is plain. A [`building`](#rooms-that-belong-together) has facades and roofs in every style.

`cave` and `canyon` take `style=rock|ice|lava|moss|sandstone|limestone|dune|crystal|abyss`. This changes surfaces and lamp colour only. `dune` is red rock above pale sand, `crystal` has violet stones that glow faintly, `abyss` is dark rock with embers.

Halls of different styles fit into one scene with their own `id`. Each one uses up to 20 of the 4,096 models a scene may have. Materials are called `Th`, style, part, such as `ThCastleWall`, `ThTempleColumn`, `ThIndustrialBrick`, `ThTimberFloor` or `ThIceRock`. `--unpack` lists them. A `mat` of that name before the first space of that style replaces it. [Four halls side by side](../examples/script/styles.ths).

### Rooms that belong together

`building` joins halls to a house. Each line names a room, its free size and the room it stands beside. Theo works out the walls, doorways and stairs.

```text
world Keep seed=4
building Keep style=castle
  room Hall 14,24,9
  room Kitchen 8,8,4 right=Hall
  room Store 6,6,4 behind=Kitchen
  room Tower 7,7,5 left=Hall shift=4
  room Cellar 10,10,4 under=Hall style=dwarven
  corridor Store Tower
end
put table 0,-1 in=Kitchen
```

| Line | Settings and effect |
| --- | --- |
| `building ID` | `at=x,y,z yaw=degrees` for the whole house. `style`, `windows`, `arch`, `roof`, `glass` and `columns` are defaults for all rooms. |
| `room NAME W,D,H` | `right`, `left`, `front`, `behind`, `above` or `under=ROOM`. `shift=2` slides it along the wall, `shift=x,y` over or under a room. `gap=3` leaves a distance and bridges it with a passage. `door=none\|open\|WIDTH`. `along=x` turns the length of the hall across. All options of `hall` but `doors` work here too. |
| `tower NAME W,H` | A [round tower](#round-rooms-and-towers) of several floors, placed like a room. |
| `link A B` | Another doorway between two rooms that touch, or stairs between two that lie above each other. `door=`, `shift=`. |
| `corridor A B` | A way between two rooms that do not touch, straight or with bends. `width=`, `height=`, `style=`, `door=`, `windows=`, `arch=`, `roof=`. |
| `entrance ROOM [SIDE]` | The way in, by default at the front of the first room, or at another side where a room stands close before it. `entrance none` closes the house. |

The first room stands in the middle of `at`. A doorway is 1.4 to 2.4 m wide and lies in the middle of the shared wall. Stairs start where both floors have room for them, with an opening in the ceiling and a rail. The slabs or boards of the upper floor are cut along the opening. A storey is as high as the lower room plus 0.6 m. `in=ROOM` after `put` counts from the middle of a room and turns with the house. Only rooms with the same floor height can touch in a doorway.

Each room keeps the wall of its own style, both stand back to back. Windows are left out where a room lies behind the wall, columns and furniture of the style where a doorway or stairs need the place. If rooms overlap or no way leads to one, the message names both. A vault leaves low side walls, use `roof=beams` there if a doorway does not fit. The rooms share the lamps of a scene and equal models, so twenty rooms need between 40 and 250 models, depending on the style and the number of different sizes. Furniture adds 30 to 40. Largest rooms get their light first.

A Godot export contains a `Marker3D` for each room below `Rooms/ID`, with its size as metadata, and `entrance`. In a [ruin](#ruins) `metadata/closed` tells that nobody gets into the room any more, and `metadata/stand` where a person stands if the floor below the marker is gone. `python tools/engine/walk.py GODOT EXPORT` sends a real character body of 1.8 m through all doors and stairs and names each room it cannot reach. With `--script AREA.ths` it also walks to every doorway and seat of [furnished rooms](#furnish-a-room). `start=x,y,z goal=x,y,z` checks other areas, `reach=60` limits the search in a landscape. [Check a finished area](check.md) adds pictures and frame times. [The whole keep](../examples/script/keep.ths).

#### Round rooms and towers

`sides=8`, `12`, `16` or `round` on a `room` line makes it round. Width and depth are the same, 3.4 to 30 m. The largest number of sides that leaves a wall wide enough for a doorway is `round`. Doors to neighbours lie in the wall that faces them, in the middle of the room.

`tower` puts several round rooms on top of each other and joins them with stairs. It works as a line of a `building` and alone:

```text
world Keep seed=4
building Keep style=castle furnish=auto
  room Hall 12,16,6
  tower Keep 8,4 floors=3 right=Hall
end
tower Watch 7,3.6 floors=4 at=30,0 style=nordic top=spire
```

| Setting | Effect |
| --- | --- |
| `W,H` | Width, at least 4 m, and height of each floor. |
| `floors=3` | 1 to 12. The rooms are called `Keep`, `Keep_2`, `Keep_3`. Battlements add `Keep_top`, where people stand in the open. |
| `sides=round` | `8`, `12`, `16` or `round`. |
| `stairs=` | `wall` climbs along the wall, usual from 5.6 m. `newel` winds around a pillar in the middle, for widths up to 7 m. |
| `top=` | `battlements` (`castle`, `dwarven`), `spire`, `dome` (`desert`, `temple`) or `flat` (`station`, `industrial`). |

Windows follow the stairs: where a flight passes a wall, its loophole rises with the steps. Furniture keeps the flight and its landings free. A zone of a round room carries `sides=`.

### Dungeons

One line builds a gate, a stair down, a main way to a goal room, side rooms with a purpose and further ways between them.

```text
world Below seed=4
dungeon Depths style=stone rooms=12 seed=3
```

| Setting | Effect |
| --- | --- |
| `rooms=12` | 5 to 32 rooms with the gate. `castle`, `nordic` and `temple` hold up to 24, `dwarven`, `elven` and `underworld` 18, `desert` 12, because their walls carry more detail. |
| `levels=` | Floors below the ground, 1 to 5, by default 1 to 3 depending on `rooms`. Each needs three rooms. |
| `seed=` | Another plan, by default the seed of the world. |
| `goal=` | `throne`, `treasury`, `crypt` or `shrine` at the end of the main way. |
| `deep=STYLE` | Another style for the lowest floor. |
| `gate=` | What stands over the stairs: open `steps` between low walls, a `vault`, a broken `arch`, a `tomb` with a gable, a `barrow` of great slabs or a `house`. The usual `auto` takes one that fits. |
| `at= yaw= base= furnish= doors= arch= roof= columns= windows= glass=` | As for `building`. Cellars have no windows. |

Every room can be reached, at least one loop lies beside the main way if the plan has room for it, and each room and corridor is a zone. The rooms are named by what they are for, such as `Guardroom`, `Cells`, `Crypt`, `Shrine` or `Hoard`. Large dungeons repeat sizes and are drawn like `quality standard`, so that they fit into one scene. `--unpack` prints the lines of the `building` as a comment above the models. Copy them without the `#` to move rooms, add doors or change furniture. Below a `landscape` line the entrance stands on the terrain and everything else lies in the ground.

Where a building beside the entrance stands lower, or its cellar is in the way, the whole dungeon goes up to 5 m deeper with longer stairs. If that is not enough, an error names the line. The same happens when a building further down in the script would dig up its rooms.

`gate=auto` looks at the style, the goal and what stands around. `stone` and `castle` get old masonry with moss, `goal=crypt` a tomb, `nordic` a barrow, `industrial` and `station` a house. Next to a building, tower or wall with `ruin=` the gate is a broken arch or only steps between walls.

Add [`marks`](theoscript.md#marks-for-the-game) to fill it: `marks start enemies=8 treasures=4 routes=4` puts one enemy into each room before any gets a second, the first treasure into the goal room and the others into rooms beside the main way.

#### Large buildings in Godot

A scene with rooms hides what lies behind closed walls. `world.gd` builds one `OccluderInstance3D` from the real wall and floor faces, so doors and windows stay open, and switches on `use_occlusion_culling` of its viewport. In a castle of 40 rooms this left 350 of 1,210 draw calls per view, shadows not counted. Web exports leave it out.

Lamps with shadows are cheap as long as nothing in their light changes: Godot keeps their finished shadow. Setting `cast_shadow`, `shadow_enabled` or a mesh draws it anew, even with the same value, so set these only when the value differs. The scripts of the export follow this rule. In a castle of 40 rooms on a landscape it took a walk around and through all rooms from about 4,300 to 2,300 draw calls per frame.

| Setting of the scene | Effect |
|---|---|
| `hide_rooms` | `false` leaves the viewport and all walls alone. Set it before the scene enters the tree. |
| `small` | A thing disappears at this many times its own size, 300 by default, 0 never. |

Leaves of gates never hide anything, because a game may open them. If you remove or move walls in the game, free the node `Walls`.

In such a scene `Collision` is a `Node3D` with one `StaticBody3D` per chunk below it, `Collision/Chunk_0_-1` for example. Set layers and masks on each of these bodies. Scenes without rooms keep one `StaticBody3D` named `Collision`.

`python tools/engine/pace.py GODOT EXPORT` flies around the building and through all rooms and prints frame times and draw calls. With `compare=1` it looks for things that are hidden by mistake.

### Desert, swamp, coast and volcano

```text
world Dunes seed=4
landscape 400,400 kind=desert oasis=true
```

One line gives the shape of the land, its soils and grass, plants and rocks, light, sky and a camera at eye height. Your own `lighting` and `camera` win. Sizes from 60 to 2000 m work, small ones with fewer things.

| Kind | What you get |
| --- | --- |
| `kind=desert` | Dunes with a long side towards the wind and a steep slip face, ripples, gravel flats with rock outcrops and scree, dry shrubs. `oasis=true` adds a pool with green shrubs and reeds beside the middle |
| `kind=swamp` | Low islands and mud between standing dark water, cypresses with wide feet, dead trees, logs, sedge, lily pads, mist. A dry way winds along Y |
| `kind=coast` | Sea with surf towards +Y, beach with driftwood, grass on low dunes and cliffs with real rock. `shore=mixed\|beach\|cliffs`, `beach=14` for its width |
| `kind=volcano` | Cone with gullies, a crater with a lake of lava, streams with drifting crust down to the plain, ash, old lava, basalt columns, burnt trees, a column of smoke |

* `height` sets the dunes, islands, cliffs or the cone, `clearing` the level middle, `density=0..3` the amount of plants and rocks, `seed` the variant. `ground`, `season`, `grass` and `flowers` work as before.
* `edge=open` goes on to the horizon. `edge=mountains` or `hills` closes the area, except at a coast.
* Buildings, `path`, `clear` and `lake` work as in every landscape. In a swamp houses and paths stand on dry ground above the water. The volcano itself lies towards +Y.
* `scatter` finds fitting places: `scatter Crate 40 -90,-90,90,90 where=flat`. The words are `dry`, `flat`, `slope`, `shallow` (up to a knee deep), `water`, `shore`, `patch` (gravel, dune sand, mud or old lava), `main`, `strand` (where the sea leaves driftwood), `thicket` (gentle ground, in groups with open land between them), `lee` (the same, on a coast only behind the dunes and cliffs) and `any`. With `where=` things stand on the ground, `snap=true` is not needed. Trees keep a distance that suits their crowns, also from the trees, boulders and fences of other lines, and `places` in the answer tells how many copies found room if it is not all of them.
* `ground ... land=desert:400,400,5,24,7` is the bare shape: width, depth, height, clearing and seed. A coast adds the distance of the shore, the width of the beach and the share of cliffs.

### Hills

`hill` raises the ground of a `landscape`, `ground` or `biome`. Everything written below it stands on the hill without a height of its own: buildings, towers, dungeons, walls, paths and scattered things.

```text
world Hold seed=4
landscape 300,300 relief=6 ground=meadow
hill 0,20 height=14 top=80,70 slope=.35
building Keep style=castle at=0,30
  room Hall 14,18,8
end
barrier -31,-6 31,-6 31,47 -31,47 close=true kind=town style=castle gate=0,-6
dungeon Crypt rooms=7 at=20,14
path 10,-100 0,-8 to=Keep
camera 70,-90,36 0,12,14
```

| Setting | Effect |
| --- | --- |
| `X,Y` | Middle of the top. |
| `height=10` | Top above the mean ground there, from -60 to 300 m. A height below zero sinks a hollow. |
| `level=` | Height of the top in the world, instead of `height=`. |
| `top=40,40` | Width and depth of the level top. Its corners are round. |
| `slope=.35` | Steepest rise of the sides, .05 to 3. They run out unevenly into the ground. A person climbs up to .8, a steeper hill gives the hint `steep`. |
| `yaw=0` | Turns the top. |

* A later hill counts from the ground that the earlier ones left. A small one on a large one makes a terrace, a negative one a pit. The sides of the later one also cut into higher ground beside it.
* The sides have to end on the ground. The error names the metres they need.
* A hill or hollow that reaches a lake, a stream or the sea is an error, and so is one that moves the ground of a building further up in the script. Only a pond that lies wholly on the top is fine, with its height in `at=x,y,z`. In a swamp the top has to lie above the water.
* Things with a height in `put` stay where they are, `snap=true` puts them on the hill.

### Buildings in a landscape

A building below a `ground`, `biome` or `landscape` line stands on the terrain. Nothing has to be measured.

```text
world Hillside seed=4
landscape 220,200 relief=9 ground=meadow
building Keep style=castle at=0,10
  room Hall 14,24,9
  room Cellar 10,10,4 under=Hall style=dwarven
end
lake 26,20 at=-45,-20
path -10,-70 to=Keep
```

* `at=x,y` puts the entrance floor at the mean height of the ground below the house. `at=x,y,z` sets that height yourself. The ground becomes level below all rooms and runs out into the hills with a slope that a person can climb. Buildings, towers and dungeons further down in the script stand on the ground that such a height raised.
* Cellars have no windows, because earth lies behind their walls, and leave no ground inside. Stairs open the ground and its collision, so a player walks down. The cells of the ground get finer along walls and openings, the rest keeps its size.
* Scattered plants, rocks, grass and trees of `biome` keep out of the house. Things you `put` stay where you put them. Without a camera line the scene shows the first house from outside, with no tree in front of it.
* `path -10,-70 to=Keep` ends at the door, `path from=Keep 20,-40 to=Lodge` leads from one house to another. A straight part that would cross a building goes around it. Paths need soils, for example `ground=meadow` in a `landscape`. `kind=cobble kerb=true ruts=.4` makes a street of [real stones](world.md#ways-of-single-stones).
* Several buildings and all waters of the next section fit into one world. Water within the walls stands on the floor, all other water is dug into the ground. A house in a lake or beyond the ground is an error that names both.

The ground line comes first. [The whole valley](../examples/script/hillside.ths). [Three furnished houses by a lake](../examples/script/lakeside.ths):

![A nordic smithy, a timber inn and a stone cottage behind a lake, joined by paths](1.4.0/lakeside.png)

### Furnish a room

One word fills a room with furniture in its own style. People can still walk through it.

```text
building Inn style=timber furnish=auto
  room Hall 12,16,6 furnish=tavern
  room Kitchen 8,8,4 right=Hall
  room Attic 7,7,3.4 above=Kitchen furnish=none
end
furnish Kitchen kitchen density=.8 seed=3
furnish 0,-30,0 camp size=18,18
```

![Twelve kinds of rooms, each in a fitting style](1.4.0/furnish.png)

| Form | Where |
| --- | --- |
| `furnish=KIND` on `building` | All rooms, `furnish=` on a `room` line wins, `none` leaves one empty |
| `furnish=KIND` on `hall` or `cave` | This hall or cave |
| `furnish ROOM [KIND]` | A room, a hall or cave by its `id` (`ThHall` and `ThCave` without one), or all rooms of a building. Replaces the word on the line above. Settings: `density=.1..2`, `seed=`, `style=` |
| `furnish x,y,z KIND size=W,D` | A free rectangle, also outside. `yaw=` turns it. On a `ground` the pieces follow its height |

Kinds are `tavern kitchen bedroom dormitory dining study library store treasury throne guard workshop bath crypt shrine cells camp passage empty`. `empty` leaves a few things behind. `auto`, the default, goes by the name of the room (`Kitchen`, `Cellar`, `Guardroom`, `Smithy`, `Bath`) and otherwise by its size.

* The furniture comes after all other lines. It leaves room for what the script puts into the room and for benches, thrones and columns of the hall.
* Doorways, stairs and links stay connected by ways at least 1 m wide where the room allows it. The first 1.4 m behind a doorway stay free. Every bed, chair and stool can be reached. High pieces do not stand before windows.
* Candles, hearths and stoves are [lamps](#lamps-in-the-game) and share the light of the scene.
* Shelves in one room hold different things that fit it: books in a library, food and dishes in a kitchen, jars and bottles in a store, tools in a workshop, linen in a bedroom.
* `bath` has a tub full of water in the look of the style, a stand with a bowl and a mirror, towels and pails. From about 42 m² on it is a bath house with a pool, benches along the walls and more tubs in the largest. `auto` finds it by `Bad`, `Badezimmer`, `Bath`, `Baths`, `Bathroom`, `Therme`, `Waschraum` or `Washroom`. The water moves in Godot, and the walls of a pool have boxes, its water has none.
* `crypt` has stone coffins and bowls of fire, `shrine` an altar with candles, a rug and benches, `cells` cages along the walls and a table for the guard. `auto` finds them by names such as `Crypt`, `Tomb`, `Chapel`, `Prison` or `Dungeon`. The pieces are also there one by one: `sarcophagus`, `altar`, `brazier`, `cage`.
* In `station` the same words give what belongs on board: consoles around a display for `throne`, computers for `library`, bunks and lockers for `dormitory`, freight for `store`, suits for `guard`, cabins with showers for `bath`. There `auto` makes the largest room without a word such a bridge, and `rack` holds suits, `hoard` crystals, and `campfire` is a heater.
* A scene holds 256 materials. When they run short, furniture uses similar ones that are already there. Nine styles in one scene still fit.
* Rooms that are too full or too small get less. A hall above 40 by 60 m is furnished around its middle.
* `theo script FILE --unpack` prints every piece as a `put` line, to move or delete single ones.

Single pieces work like all catalog models, for example `put wardrobe 2,3 in=Attic`. They take the style of that room, `style=` on a `prefab` line changes it. A chair, bench or throne beside a table, desk or counter turns towards it (`put chair front=table`), unless the line has a `yaw=`. Copies of shelves, beds, books, bowls, sacks and hoards differ in a few variants.

| For | Pieces |
| --- | --- |
| Sitting and sleeping | `table chair bench bed stool throne desk stand` (a small table) `lectern` |
| Storing | `shelf chest wardrobe counter barrel crate sack rack` (weapons) `hooks` (jars, pans and herbs for a wall) `hoard` (gold) |
| Working and heating | `stove workbench anvil campfire` |
| On the floor and on tables | `rug runner plate cup bowl book jug candle` |
| Outside | `tent fence` |
| Streets and yards | `well stall cart trough haystack woodpile gravestone beehive clothesline privy signpost lantern_post` (with its light) `inn_sign smithy_sign bakery_sign store_sign` |

### Villages and towns

One line makes a place where people live: streets that follow the ground, houses for different trades with furnished rooms, a market, a church with its graves, gardens, farms, lanterns and trees.

```text
world Valley seed=7
landscape 500,500 relief=9 ground=meadow edge=hills cover=mixed
lake 90,60 at=120,40
village Aubach houses=20
```

| Line | Settings and effect |
| --- | --- |
| `village NAME` | 5 to 100 `houses`, 20 by default, in loose rows with fenced gardens behind them, farms and fields at the edge and an old tree on the green |
| `town NAME` | 40 `houses` by default, narrow and close together, with a paved market, a town hall, side streets and kitchen gardens inside the wall |

| Option | Effect |
| --- | --- |
| `style=` | One of the [styles](#one-word-for-the-character) or your own, or several with commas: `style=timber,stone`. A timber village gets a few colours of plaster, and a church of stone |
| `church=` | The style of church and town hall |
| `at=x,y` `yaw=` | The middle and the direction of the main street. Without them the place looks for level, dry ground and follows the slope or shore |
| `furnish=false` | Empty rooms |
| `wall=true\|false` | A town wall close around the houses, with towers and a gate for every road that leaves, usual for towns from 16 houses. A palisade around a village |
| `seed=` | Another place on the same ground |

* The ground, waters and roads come first. An existing `path` near the middle becomes the main street. Streets avoid steep ground, water, and what the script puts there. Without a ground line the place brings a small landscape of its own, without a `camera` one that looks up the main street.
* The seed picks the plan: houses along one street, two streets that cross beside the market, or a lane around the green. Up to 15 houses share one street, more bring side lanes. In a town a street runs into the square. Country roads lead from the main street to the edge of the ground, in a town through its gates, which have a tower on each side. Free ground inside the wall becomes orchards, and a well, a cart or a trough closes a lane that leads no further.
* Every doorway has a [door that opens](#doors-and-things-to-use).
* A smithy, a bakery, a store and more appear with the number of houses. Signs hang before the houses of the trades.
* [`marks`](theoscript.md#marks-for-the-game) keep enemies, camps and treasures out of the place, unless `in=NAME` names it.
* If the ground has no room for all houses, the error names how many find a place.
* `places` in the answer counts what was asked for and what stands there, such as `"fields":[17,18]`, and `missing` gives the place and the reason for the rest: no free ground behind a house, no level field around a farm, water in the way of the wall.
* The church has a nave, a steeple and a round choir with its altar. Its style follows `church=`.
* `theo script FILE --unpack` prints the place as ordinary lines: `path`, `building` with its rooms, `put`, `site`. Keep that file to move a house, change its rooms or add your own.

### Doors and things to use

```text
interactive
building Inn style=timber furnish=auto doors=true
  room Hall 9,11,5 furnish=tavern
  room Kitchen 7,7,3.4 right=Hall
end
prefab Gate door style=castle
put Gate 0,-20,0
```

`doors=true` on a `building`, `tower` or `dungeon` hangs a door into every doorway of a person, in the construction of its style: boards on ledges with strap hinges, panels with bronze, steel with a window, leaves that slide into the wall in a `station`. Openings from 1.45 m on get two leaves. On a `hall` the same option takes the number of its doorways along: `doors=2,true`. Without the word everything stays as it was.

* Theo measures each finished opening, so a door fits an arch as well as a straight lintel. It tries both sides of the wall, both hinges and three angles, and takes a door that hits neither wall nor furniture nor another door and does not rest before a stair. If none fits, the opening stays free. `furnish=` keeps the swing free.
* `put door` is one door with its casing, 1.05 by 2.15 m, for a wall of your own. Its front faces -Y and it opens that way.

`interactive`, one line before the things it is for, makes catalog pieces usable. Give words to choose: `interactive chests,lamps,fires,seats,beds`.

| Word | Effect |
| --- | --- |
| `chests` | The chest has a lid with hinges at the back and an inside with cloth and boards |
| `lamps` `fires` | The hanging lamps of rooms and styled halls, `lamp`, `candle`, `campfire`, `stove` and `brazier` can be put out: light, flame and glowing parts |
| `seats` `beds` | `chair`, `stool`, `bench`, `throne` and `bed` have points where a person sits or lies |

Own models do the same with [`usable` lines](theoscript.md#parts-that-move-and-burn). How a game opens them: [things to use in Godot](world.md#things-to-use). The [check](check.md) reports a door or lid that hits something as `door`.

### Factories and stations

`style=industrial` and `style=station` are finished outside as well, and a doorway keeps the end wall of the style around it.

```text
building Works style=industrial glass=true
  room Hall 14,20,7
  room Office 8,10,4 right=Hall
  room Loft 14,12,4 above=Hall
end
```

* `industrial`: brick piers with tall glazed bays, cornices, downpipes, a canopy over the entrance. The default roof is a saw tooth with glass, `roof=flat` brings skylights, `pitched` and `vault` sheet metal. Halls from 120 m² on get a chimney.
* `station`: hull plates between ribs, lines of light, airlocks, coolers, dishes and masts. The underside is finished too, so a station may hang in space: `building Base style=station at=0,0,40`. A `corridor` or `gap=3` becomes a tube with windows.

Beside a higher room a `pitched` or `vault` roof goes on from its ridge up to the wall. Two such roofs side by side leave a valley, so give one a `flat` roof or use a `gap`. Both have stairs and rails of their own. The largest cost is outside: a station with ten rooms has about twice the triangles of its rooms alone.

### Temples and desert houses

`style=temple` and `style=desert` are finished outside as well, without further options. `base=1.2` lifts the floor above the ground, so that the base shows.

```text
building Shrine style=temple base=1.2
  room Hall 9,12,6
  room Side 6,6,4 right=Hall
end
```

| Style | Outside |
| --- | --- |
| `temple` | A stepped base, a portico of two to eight columns before the entrance, half columns along the walls, an architrave with teeth and shields, gables and a low tiled roof |
| `desert` | Thick plaster with a painted foot, a tall tiled portal with a horseshoe arch, lattice windows, wooden bays on upper floors, a tile band and a parapet with merlons, a dome over the largest room |

`base=1.2` puts 1.2 m of base below the floor and steps with a smooth ramp before the entrance, up to 3 m. It works on a flat ground, in a landscape and with a cellar. Without it the base stays in the ground. The portico becomes a small porch where the wall is too narrow. `roof=pitched`, `vault` and `open` change the roof. `mat ThTempleRoof` and `mat ThDesertPlaster` before the building replace the tiles and the outer plaster.

### Castles and country houses from outside

Rooms of a `building` in `castle` or `stone` are finished outside as well. There is nothing to switch on.

```text
world Castle seed=4
building Castle style=castle
  room Hall 12,18,8
  room Kitchen 7,8,4 right=Hall
  room Tower 6,6,12 left=Hall shift=4
end
```

| Style | Outside |
| --- | --- |
| `castle` | Ashlar in courses, dressed corners, buttresses, lancets, cross slits in walls without windows, battlements on corbels, slate roofs behind them and a gabled porch with torches. A room that stands higher than its neighbours becomes a tower with turrets on its corners. |
| `stone` | Field stone with pale corners and window frames, sash bars, shutters, flower boxes, tiled gable roofs with an attic window and chimneys, and a wooden porch. |

* Roofs follow the neighbours: a roof beside a higher room leans against its wall, equal rooms meet in hips, and a room below another one has none. `roof=open` leaves the room open, in a castle between battlements.
* Height makes the silhouette. Give one room of a castle at least 3 m more than the rest. Rooms of a country house look right between 2.6 and 3.6 m.
* The foot of the walls reaches 35 cm below the floor. On a `landscape` or `ground` the terrain meets it by itself.
* Rocks and trees of a `landscape` keep away from the building, if the building stands below that line in the script.
* Materials start with `ThCastle` and `ThHouse`, such as `ThCastleSlate`, `ThCastleAshlar`, `ThHouseTile`, `ThHouseShutter` and `ThHouseStone`. A `mat` before the building replaces one.
* In standard quality a room brings 25,000 to 60,000 triangles in `stone` and 70,000 to 120,000 in `castle`, with its inside but without furniture. Rooms with many free walls need most. Use `quality blockout` while you plan.

### Dwarven and underworld halls from outside

`dwarven` and `underworld` have an outside too, without any further line:

```text
world Forge seed=4
ground size=150 cover=meadow
building Forge style=dwarven
  room Hall 14,24,9
  room Smithy 8,8,4 right=Hall
  room Tower 7,7,5 left=Hall shift=4 roof=beams
  room Study 7,7,4 above=Tower
end
camera -14,-32,7 0,-4,5 fov=50
lighting golden_morning
```

| Style | Outside |
| --- | --- |
| `dwarven` | Coursed stone on a stepped plinth, piers and tablets between barred slits with fire behind, corner towers with runes, a roof of stone steps between stepped gables, forge chimneys at closed ends, an entrance between two pylons with fire bowls |
| `underworld` | Columns of basalt above embers, ribs of bone at every bay that run on over ragged slates to a ridge of spines, narrow windows with claws, spires at the corners, cracks in the gables, an entrance below crossed tusks |

* `roof=` shapes the outside too. `flat` gives low roofs, `open` a parapet around the open room.
* A room below or beside another one only shows what stands free. Cellars have no outside.
* `windows=tall` or `high` puts real windows into free walls. Without them the outside has blind ones that glow.
* Walls, plinths and tusks stop a player up to head height, roofs, sills and thorns do not.
* `quality blockout` keeps walls, corners and roofs without small parts.

### Timber, nordic and elven houses from outside

Rooms of a `building` in `timber`, `nordic` or `elven` are finished outside in the same way.

```text
world Lodge seed=4
building Lodge style=nordic at=0,0,.15
  room Hall 10,14,6
  room Kitchen 7,8,4 right=Hall
  room Store 6,6,4 behind=Hall
end
```

| Style | Outside |
| --- | --- |
| `timber` | Timber framing with braces and pale plaster on a stone foot, windows with shutters, shingle roofs with attic windows and brick chimneys, and a small roof above the door. |
| `nordic` | Upright staves between round posts, a carved portal, shields, and steep roofs with crossed dragon heads: shingles on the main room, turf on lower ones. |
| `elven` | Pale walls between trunks that grow out of the ground, blind windows with trees, swinging leaf tiles, friezes, and a roof of leaves with two lamps at the door. |

* Roofs follow the neighbours as those of a castle do, and `roof=open` leaves a room open.
* Low rooms suit `timber` best, 2.8 to 4 m. `nordic` and `elven` gain from one hall that is clearly higher than the rest.
* Beside stairs nordic rooms leave out the benches along the walls, so at least 0.9 m stays free.
* Large buildings get larger shingles and tiles and fewer small parts. That keeps the export small.
* Materials start with `ThTimber`, `ThNordic` and `ThElven`, such as `ThTimberPlaster`, `ThTimberShingle`, `ThNordicWall`, `ThNordicShingle`, `ThElvenFront` and `ThElvenLeaf`. A `mat` before the building replaces one.

### Your own style

One `style` line turns a built-in style into your own. Halls, buildings, caves, canyons and furniture then share its colours. The shapes stay those of `from=`.

```text
world Frosthall seed=1907
style Frost from=castle rock=ice roof=vault windows=high lamp=eaf2ff
  mat Wall 9fb2bd rough=.7
  mat Cloth 2c4a66
end
hall 14,24,9 style=Frost
cave 14,18,7 style=Frost at=40,0
put table 0,0
```

![Three own styles: jade and black lacquer, a palace below the sea, a walnut station](atelier/own-styles.png)

A style without `mat` lines needs no `end`. It may stand anywhere in the script, and a scene may have several. Names have up to 24 letters, digits or `-`.

| Option | Effect |
| --- | --- |
| `from=castle` | Any style of halls or caves, `stone` if left out. `rock=ice` adds the look of caves to a style of halls. |
| `palette=WALLS,WOOD,CLOTH,METAL` | One to four colours `RRGGBB` for everything of that kind. Trim stays lighter than the walls and a dark floor darker. |
| `tint=5fb3ad,.45` | Moves every colour towards one hue, by 0..1 (.6). Brightness stays. |
| `shade=.6` | Makes every surface darker or, above 1, lighter. |
| `arch=` `roof=` `windows=` `columns=` `glass=` | Defaults for the `hall` line, which still wins. |
| `aisles=14` `bay=.3` `wall=.9` | Columns appear from this width of the hall on. Length of a bay as a share of the width. Thickness of the walls. |
| `goods=base` | Furniture stays as it is in the built-in style and shares its models. Houses in several colours of one style then cost little more than one. |
| `lamp=eaf2ff,1.2` | Colour of lamps and flames, then their power beside the built-in one. The colour alone makes a room neither brighter nor darker. A pale colour is enough. |

A `mat` line inside a style names a role instead of a material and changes only what it says. `mat Wall 9fb2bd` keeps the stone, `mat Floor rough=.2` keeps the colour. Another `detail=` or `texture=` replaces the old one, and `material Wall {...}` replaces everything. `Wood` also covers `Board`, its twin with level grain. Things with a shade of `Wood`, `Cloth` or `Metal` of their own, such as a blanket, follow it. `theo library list --find castle --details` names all roles with their colours. In a style of halls `Floor` and `Stone` belong to the hall. Write `CaveFloor`, `CaveStone` or `GoodCloth` for one group only. Tint and palette do not touch roles you set yourself.

Buildings take own styles as well, for the whole house or a single room. All options of the style work there, a thicker `wall=` moves the neighbours outwards. Options on the `building` or `room` line win.

```text
building Keep style=Frost
  room Hall 14,24,9
  room Kitchen 8,8,4 right=Hall style=castle
end
```

In the scene the materials are called `Frost_Wall`, `Frost_GoodWood` or `Frost_CaveRock`, so `Frost` and `castle` can stand side by side.

One command shows a style with a hall, furniture, a cave and every material. It takes a built-in name, a `.ths` or a `.thlib` file. Without a graphics card `--samples 4` is faster:

```sh
python tools/theo.py library sheet examples/styles/jade.ths -o jade.png
```

To share styles, save them into a [collection](library.md#eigene-stile-teilen). Three examples: [jade](../examples/styles/jade.ths) in one line, [reef](../examples/styles/reef.ths) and [retro](../examples/styles/retro.ths).

### Change and check

These are starting points, not finished rooms. Another `seed` gives another rock face. Define `ThWall`, `ThTrim`, `ThFloor`, `ThTimber` (ceiling of a stone hall, `ThHouseBoard` in a building), `ThRock`, `ThSoil`, `ThCliff`, `ThSand` or `ThMount` with `mat` **before** the line for other surfaces, and add your own models to the space. `--unpack` prints the walls of a hall as ordinary shapes. Rock appears there as one editable shape: `cavern`, `gorge` or `ridge`, see [the TheoScript guide](theoscript.md).

Rock relief only leads away from the free space, so the measured size is the planned one or slightly more. Collision uses boxes. Halls, cave floors and passages are walkable. Columns, benches, desks and fires stop a player, steps can be climbed. Windows, trees, roofs and small trim do not stop a player. Boxes along slanting rock stand in front of the visible surface, usually less than a metre at foot height, more in very large caves, above head height and in tight bends. Mountains and hills begin with a steep foot at the named edge, and a player stops there. Walk the route in your engine. A cave may be 16 times as long and 6 times as high as its narrow side.

## Plants and fields

Put or scatter a plant by its name. Its models appear on their first use, several of each kind, in the season of the scene.

```text
world Croft seed=12
quality hero
ground cover=meadow relief=2 season=summer
field 0,12 20,14 crop=wheat
scatter bush 40 -20,-20,20,20 snap=true scale=.8,1.2
scatter flower 60 -12,-8,12,4 snap=true
put willow -9,3 snap=true
```

| Group | Names |
| --- | --- |
| Shrubs | `bush`, `berry_bush`, `flower_bush`, `dry_shrub`, `cactus` |
| Herbs | `fern`, `flower`, `flower_bed`, `mushroom`, `reeds`, `cattail`, `ivy` |
| Trees | `palm` (coconut), `date_palm`, `birch`, `willow`, `spruce`, `scots_pine`, `oak_tree`, `beech`, `linden`, `dead_tree`, `stump` |
| Crops | `cabbage`, `pumpkin`, `carrot`, `tomato`, `corn`, `wheat`, `vine` |

* The season follows `biome`, or `season=` of `ground` and `landscape`. In winter shrubs and leafy trees are bare, spruce and pine carry snow. `quality standard` and `blockout` draw fewer leaves.
* For other settings define the plant yourself: `asset Rose flower_bush height=1.5 color=c02040 variants=3 season=autumn detail=.6`. `form=` chooses a kind of `flower` (`tulip`, `daisy`, `poppy`, `bellflower`, `sunflower`), `mushroom` (`brown`, `red`) or `cactus` (`column`, `barrel`, `paddles`). `form=windswept` bends an `oak_tree` or `scots_pine` away from the wind of a coast. `color` is that of blossoms, berries or fruit. Your own model of the same name always wins.
* Every plant has two simpler forms of its own for the distance, the trees of a forest three, so leave `lod` out. Leaves, grasses and thin trees move in the wind of Godot. The `wind` value of the materials has the direction and strength.
* `spruce`, `scots_pine`, `oak_tree`, `beech` and `linden` are made for forests of thousands: `scatter spruce 800 -100,-100,100,100 snap=true yaw=0,360 scale=.7,1.25 spacing=3`. `fir` and `oak` stay the plain trees of older areas.
* Only trunks and cacti stop a player. Everything else has no collision.
* `ivy` climbs the wall behind it. Put it in front of the wall, its leaves look to -Y.

`field CENTRE WIDTH,LENGTH` ploughs a piece of land and plants it. The furrows follow the terrain and run along Y, `yaw=` turns them.

| Option | Meaning |
| --- | --- |
| `crop=wheat` | Also `cabbage`, `corn`, `vines`, `flowers`, `carrots`, `pumpkins`, `tomatoes`, any plant above or your own model. |
| `rows=.62 spacing=.7` | Metres between the rows and along them. Each crop has its own default. |
| `furrows=false` | Plants only, without soil. |
| `season= seed= detail=` | As for a plant. |

Nothing is planted into water, buildings and paths, and `scatter` keeps out of fields. A side is 1 to 250 metres long. Large wheat fields need many copies: 100 by 100 metres are about 23,000.

## Walls and fences in one line

`barrier` builds along points. The line follows the finished ground, joins its corners at any angle, works its ends and leaves a gate where a `path` crosses it.

```text
world Farm seed=3
ground cover=meadow size=60 relief=1
path 4,-26 4,0 8,22 kind=gravel
barrier -12,0 12,0 14,10 -10,12 close=true kind=fieldstone height=1.2 style=timber
barrier -20,-8 -4,-10 kind=rails gap=-12,-9,3
```

| `kind=` | What it is | Height, thickness |
| --- | --- | --- |
| `fieldstone` | Dry stone wall with cope stones and piers at its gates | 1.1, 0.5 |
| `ashlar` · `brick` | Dressed stone or brick with a coping | 1.8, 0.45 · 1.8, 0.36 |
| `plaster` | Garden wall with a small tiled roof | 2, 0.36 |
| `town` | Town wall with battlements, a walk on top, arched gates and towers | 6, 2.6 |
| `palisade` | Pointed logs | 2.8, 0.2 |
| `planks` · `wattle` · `rails` | Board fence, woven fence, posts and rails | 1.6 · 1.2 · 1.2 |
| `iron` | Railing with spear points on a low plinth | 1.7, 0.34 |
| `hedge` | Clipped hedge | 1.5, 0.8 |

| Option | Effect |
| --- | --- |
| `height= thickness=` | Other sizes than those of the kind. |
| `close=true` | Joins the last point to the first one. A line that ends where it starts closes by itself. |
| `gate=x,y` · `gate=x,y,3\|x,y` | A gate at the nearest place of the line, optionally with its width, several with `\|`. `gap=` leaves the place open without a gate. |
| `crossing=gate\|gap\|none` | What a crossing with a `path` becomes. |
| `towers=corners\|N\|x,y\|...` | Towers of a town wall at its corners, N along the line, or at the named places. The walk leads through them. |
| `side=right\|left` | Outer side of an open line, seen along it. Battlements look that way. A closed line looks outwards. |
| `style=` | Colours of one of the eleven styles or of [your own](#your-own-style). |
| `ruin=0..1` | [A ruin](#ruins) of the same wall. |
| `z=` | A fixed height, for example on a floor. |
| `variants=1..5` | Fewer different pieces, for a place with many fences. Lines without an `id` share equal pieces. |
| `id= seed=` | Name of its models, another set of stones. |

A side is straight between two points, up to 256 points make a curve. Pieces repeat as instances with variants and carry simpler shapes for a distance, so a long fence stays affordable. Scattered plants, grass and stones keep off the line. Collision is one closed row of boxes that follows a slope, a player walks on the walk of a town wall and through its gates and gaps.

### Ruins

`ruin=0..1` works on `barrier`, `hall`, `building` and `tower`.

```text
world Abbey seed=4
ground cover=meadow size=80 relief=1
building Abbey style=castle ruin=.6
room Nave 9,20,9
room Cell 6,7,4 right=Nave
end
barrier -16,-14 16,-14 16,16 -16,16 close=true kind=ashlar ruin=.5 gap=0,-14,3
```

* A larger value takes more away from the same ruin, the same `seed` gives the same one, and 0 changes nothing. `seed=` on the line picks another ruin.
* The roof goes first, then the upper parts of the walls. Whatever has lost its hold falls as well, so nothing hangs in the air. A ceiling or roof stays only a good metre out from a standing wall, or between two if it is as wide there as it is long, and a lamp goes with its ceiling. The roof of a wall tower stays whole or as a ledge along the sides that still reach it. High walls break in slopes and steps, a piece is never a thin spike. Broken edges run through stones and timber, rubble of the lost walls and beams lie below the place they fell from, and moss grows on the breaks.
* The floor on the ground stays. Upper floors fall with the walls that carry them. The rubble of halls and buildings is low and has no collision. Furniture you place yourself is not touched, that of `furnish=` belongs to the building.
* A door goes when the wall around it has a hole. From `ruin=.3` on many others are missing as well, and some leaves lie on the floor. The doors that are left still open.
* An upper room that has lost its floor or its stairs stands in the receipt under [`closed`](check.md#in-every-receipt). Neither enemies nor treasures of `marks` are placed there.
* From `ruin=.3` on all flames, lamps and glowing panes of the building are out, `lit=true` keeps them. A room whose ceiling still stands is dark then. Below that, only those go out that nothing carries any more. Open roofs and broken walls of a ruin count as intended, `hole` and `dark` do not report them.
* What is solid follows what is left, in steps of less than a metre. Rubble on the ground is not solid.
* A broken copy needs its own shape. A ruined building therefore has more models and triangles than a whole one.

## Water in one line

```text
world Shore seed=5
biome heath summer
lake 18,14 at=0,2
lighting golden_morning
```

Each line lowers the ground, builds a bed that gets deeper, a bare wet bank and a clear surface, and places stones, reeds and grass along the shore. Scattered plants and trails keep out of the water. Without any ground, hall, cave or canyon the line brings its own ground, and without a camera the first water sets one. All of them can be repeated.

| Line | Defaults and options |
| --- | --- |
| `lake W,D` | Irregular shore, depth from the size. `rough=0..1`, `waves` |
| `pond W,D` | The same with green water, mud and lily pads |
| `sea [W,D]` | 260 by 400 m towards local +Y. `beach=10`, `waves=.34`, foam on the crests |
| `canal W,L`, `basin W,D` | Straight walls with a coping, `wall=Material`, `rim`. In a `hall`, `cave` or `canyon` it stands on the floor with a rim of 0.45 m |
| `river stream\|mountain course=x,y\|x,y\|...` | Runs from the first to the last point. A third number is the width there. `width=4`, `waterfalls=0..8`, `step=1.1` metres each, `speed`. The upper end lies higher by all falls |

Common options are `at=x,y,z yaw id seed depth`, `bank` for the width of the shore, `water=clear|green|dark|turquoise|blue|lava` or a hex colour, `shore=gravel|sand|mud|rock|basalt|beach`, `stones=0..3` and `reeds=0..3`. The materials are named after the line, for example `LakeWater`, `LakeShore` and `LakeBed`. A `river` with neither `course` nor `depth` still builds the raised brook of earlier versions, with the same shapes and places. Add `depth=.6` to switch such a line to the new river.

The ground gets finer along a shore by itself, so a river keeps narrow banks on a large landscape too, and the grass ends in a smooth line. The shore changes between narrow parts and broad bars, `rough=0` keeps it even. Beside a waterfall the banks slope down past the lip. All waters of a scene share a budget of fine squares: with many or very long ones the squares stay larger and the shore gets wider, at least 2.6 squares. `--unpack` shows both as `bank` and `fine` on the `dig` line.

### Lava

`lake 20,14 water=lava` or `river stream course=... water=lava` fills the bed with glowing rock below plates of drifting crust, between banks of basalt. `grade=12,7,3,0` gives a river the height at each point of its course, so it runs down a slope. Lava closes the ways: the check reports a `path` that leads through it, a bridge or planks above it are fine.

In Godot the crust drifts and the cracks glow. Each body is an `Area3D` in the group `lava` with its data in the metadata `lava`, so `body_entered` can start your damage. It is not part of the group `water`.

### Water in Godot

The game export moves: waves, current, colour by depth, soft shore, foam at stones and falls, spray and mist. Forward+ refracts what lies below. Mobile and Compatibility use a cheaper version without screen and depth textures. On the world node `water = false` returns to the plain library materials, and `water_material` puts your own material on every surface.

Water never collides, its bed does. Each body is an `Area3D` in the group `water` with its data in the metadata `water`. The standing water of a swamp is one body of the kind `swamp` and ends at cellars and dungeons. Ask the world node for one position:

```gdscript
var here := world.water_at(player.global_position)
if here and player.global_position.y < here.level:
    velocity += here.flow * delta  # also here.depth and here.area
```

## Lamps in the game

```text
world Tavern seed=4
hall 8,12,4 style=timber lamps=2
mat Wax e8dcc0 rough=.5
mat Flame ffb050 glow=9,5,2
model Taper
 cylinder Wax 0,0,.1 .02 .2
 orb Flame 0,0,.23 .01,.01,.03
 glow 0,0,.24 power=.4 range=3 color=ffc070 flicker=.2
end
put Taper 1,2,.8
prefab Post lamp at=-2,2 lit=true
light at=0,3,3 power=20 range=9 flicker=.05
```

`glow POINT` inside a model is a light that every placed copy carries. Defaults are `power=.4`, a `range` that fits the power, `color=ffc070`, `radius=.05` and `flicker=0`. A model takes eight. A copy at twice the size has four times the power and twice the range. The shapes of a flame or glass stay as they are, so give them a material with `glow`. The catalog `lamp` lights up with `lit=true`. Outside a model the same line places a single light in the world, up to 4,096 of them. Rooms get theirs this way once a scene has more than 160 room lamps.

`--godot` and `--godot-only` write the `at` lamps of a script, those of `hall`, `cave` and `canyon` and every glow into the node `Lights`. An `area` light becomes a wide spot. Suns, the sky and `shaft` stay in the preview. `game=false` on a `light` keeps it there too, `game=true` sends a shaft along. `--no-lights` writes the scene without lamps, as before version 1.4.

| Property of `Lights` | Meaning |
| --- | --- |
| `enabled` | All lamps on or off. `switch(position, on)` does it for the nearest one. |
| `energy` | Factor for all of them. |
| `limit` | Lamps that are lit at the same time, those that matter most to the camera first. 0 means 64 in Forward+ and 8 in Mobile and Compatibility. The others keep their glowing material. |
| `shadows` | Lamps that cast shadows. -1 means the nearest 4, and none in Compatibility, where a shadow makes a lamp too bright. |
| `distance` | Metres after which a lamp is dark. Windows of buildings [stay lit](world.md#rooms-behind-distant-windows) beyond. |
| `flicker` | The calm flicker, the same after every start. |

Lamps fade in and out over a quarter of a second. Mobile and Compatibility light one mesh with 8 lamps at most, so a long hall full of candles is much darker there. Add some ambient light to your game. The body of a model with a glow casts no shadow from these lamps. It moves to render layer 20 for that, which a camera sees unless its cull mask was changed.

A picture takes 256 lights. Up to eight, each one is traced at every point. Beyond that, eight are chosen per point by how much light they can bring, so more samples make the picture calmer. `clear=.1` on a `light` lets it shine through its own glass or flame for that many metres. If the glows exceed the limit, the strongest ones seen from the camera remain, and `lamps.seen` in the receipt gives their number.

## Keep the parts that fit the reference

Choose from `fallen_bell`, `gate`, `spire`, `cloister`, `lodge`, `bridge`, `stairs`, `paving`, `oak`, `fir`, `root`, `buttress`, `river_rock`, `moss`, `debris`, `lamp` and `leaves`. Some large pieces span several internal models. The source name still moves the whole object. A default piece needs no `prefab` line, `put lamp 2,1` is enough. Each variant needs at least one placement. Paving, upright buildings and the gate use different pivots. Check their position against adjoining surfaces.

```text
world Portico seed=23
quality hero
mat ThCut d9cbb7 rough=.58 detail=stone wear=.44
prefab Gallery cloister at=-2.64,1,0
prefab Light lamp
row Light 2 -2.72,-.9,0 5.44,0,0
camera 1,-14,3 0,1,4.2 fov=46
lighting overcast
```

Use `theo script FILE --unpack` to obtain editable TheoScript. Redirect stdout to a **new UTF-8 file** with a UTF-8 capable shell. `--expand` emits world JSON for compatibility. Avoid returning either large output to the agent. To keep token use small, extract a single model at a time and edit its profile, joins and material definitions. A full unpack locks in the generated dimensions and may report `quality=custom`. Check geometry, shading, placements and studio separately.

For open country there are `strata Rock/Dark 4,3,1.6 beds=5 sides=20 lean=.4 dip=8` for layered outcrops, `columns Basalt 3,2,4 thick=.34` for basalt, `snag Wood 7 limbs=6 levels=3 thick=.2 roots=5 flare=1.6 beard=Moss` for a dead tree (`firm=true` makes its trunk solid, not the air between its limbs), `shrub Wood/Leaf 1.2 stems=14 leaves=4 spread=.9` and `driftwood Wood/Bark 3.4 thick=.17 limbs=4`.

Inside `model … end` the shape `crown Leaf/Moss 0,0,4 1.6 twigs=9 leaves=8 stem=Bark length=.31` grows folded leaves from branch tips. `fir Moss 8 tiers=11 arms=7 pairs=2 stem=Bark snow=Snow` needs an existing snow material, or omit `snow`. `brook` accepts `minfoam` (0 to `foamwidth`, default 0) as a minimum scale for small wake droplets. The catalog uses it to protect the single-precision mesh on long runs. The [nature guide](nature.md) covers water, root contact and PBR controls.

## Read the evidence

* `--draft` skips automatic surface baking and keeps the selected geometry. It is restricted to checks, previews and reviews. For final delivery rebuild without it. Use `--stats` for compiler time, model time, stored versus instanced triangles, script size and expanded sizes.
* `--concept PICTURE` adds `concept.png` to a review, with the concept beside the main view, outlines and light. [How to read it](concept.md)
* `--review --brief` also writes `review.short.json` with warnings, triangle counts per copy and optional focus coverage. `theo review FOLDER` reads an existing full review. Inspect both images and keep the full report for comparison.
* `--review` by itself writes only `world.png`, `angle.png` and `review.json`. It uses full geometry, the beauty pass, up to 768 pixels on the longer side and up to 8 samples. It preserves the authored main camera. Without `--focus` the second view orbits the target. For a named focal object up to 18 small visibility probes share one CPU acceleration structure. Theo selects a second view that rewards visibility and penalizes clipping. The chosen render device traces both final review views. Check their actual `renderer` values.
* Pixel-centre object IDs distinguish model pixels from sky. The report lists visible models, dominant screen coverage, optional focus coverage, brightness percentiles, clipped and near-black fractions, horizontal contrast edges and a small RGB grid. Flags include sparse geometry, hidden subjects, missing baked detail, flat materials, blown highlights and very dark scenes. A deliberate low-poly style can trigger these warnings. `attention` calls for inspection. `inspect` still requires human or agent review. Neither is a numerical art score.
* Use `--preview` for native full-resolution output. Its `view.png` is a distance-selected layout from the same camera. The two-angle check is `--review`. Keep exported source, fixed seeds, review and final preview together.
* `--godot-only` makes three files for the game. `--godot-stage` makes a separate three-file inspection copy with camera, lights, environment, highest Theo mesh level and an optional animated `ThWater` preview. Copy `world.tscn`, `world.gd` and `library.glb` together, plus `actors.glb` and `actors.gd` for [scenes with figures](theoscript.md#figures-in-godot). Open the scene and run it. Stage light energy is approximate and adjusted for Compatibility. Path-traced bounce lighting, shadows, refraction and volumetric effects can look different. Test routes and add collision for any custom architecture before using it as a level. The ordinary game export keeps its existing distance rules. `--meshopt` remains a separate export.
* To verify an imported stage use `python tools/engine/area.py GODOT_EXE STAGE_FOLDER REVIEW_FOLDER/review.json`. Supply a trusted generated stage and the matching complete review without a studio override. Godot executes the stage script in a temporary project and checks actual triangle counts, meshes, camera, light count, collision count and material maps. `doctor --godot GODOT_EXE` runs this on the calibration scene. The default calibration inspects the GLB and works without Godot.

## Reproduce and iterate

Run `python tools/theo.py compare FIRST/doctor.json SECOND/doctor.json` for calibration or compare two `review.json` files from your own job. The reports contain diagnostic fingerprints, never a proof of authenticity. `source_id` covers engine sources, embedded shaders, manifests and lockfile, independent of line-ending conversion. `script_id` includes comments. `geometry_id` covers triangle positions, `placement_id` covers instance transforms, `shading_id` covers packed vertex and material data, and `studio_id` covers the authored studio, camera position and focus. Numeric or toolchain differences can change IDs. Equal model payloads and different pictures point to the renderer or studio. Compare CPU against CPU first. A failed calibration or engine import surfaces as `calibration` even if the embedded previews match. A change to the number of surfaces, textures or instances is listed separately. Identical warnings in two equivalent reports still need inspection. The image check uses mean absolute difference of 8 × 6 RGB cells per view with a tolerance of 5 levels out of 255. Inspect the actual PNGs for fine detail.

For fast local revisions use `theo script FILE -i --godot-only --delta -o REVISIONS`. A placement-only edit writes just a new `world.tscn` when the library remains unchanged. Keep the matching base files. For separate jobs use `python tools/theo.py batch -o RUN --workers 3 --mode check A.ths B.ths`. Modes are `check`, `review`, `preview`, `godot`, `stage`, `glb` and `meshopt`. The queue accepts 1–256 files, up to eight processes, and divides `THEO_JOBS` between workers. Each receives up to 32 jobs for the native model and CPU preview phases. GPU and auto previews stay in a single lane. Review flags count as `attention`. A failed job leaves successful siblings available and returns status 4. Each run exits when its list is complete.

See [the integration guide](../tools/mcp/README.md) for controlled MCP exports. No agent needs to send a world JSON document or a GLB through the text context.
