# Instanced scenes

![Morning in the hamlet, rendered by Theo on the CPU](atelier/hamlet.png)

The [hamlet](../examples/world/hamlet.json) combines building modules, 16 terrain tiles, foliage, fence rails, lamp posts and a handcart with two axles. Each model is built once. A placement changes its position, yaw and uniform scale. Editing the shared recipe updates every placement on the next build.

See [TheoScript](theoscript.md) for compact area descriptions and [lossless GLB transport](meshopt.md) for `--meshopt`. Keep Godot exports separate. [Automatic surface transfer](nature.md#transfer-surfaces-to-a-glb) uses `atlas` and `bake_normals.surface` on a prototype.

## Run

From the repository root, pick new output directories.

```sh
theo world examples/world/forest.json -o grove --godot
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats
theo world examples/world/scale.json -o forest50k
```

Open `village/world.png` to see the full scene. `view.png` uses the same camera with distance-based simplification and culling. The two static GLBs work without a runtime. The [studio file](../examples/world/morning.json) uses 1,280 × 720, 24 samples, one secondary bounce and 32 rendering threads. For the image on this page change `size` to `[1440,810]`, `samples` to 48 and `bounces` to 2. A plain `--preview` uses a smaller 768 × 432 studio.

## Write a job

```json
{
  "v": 1,
  "seed": 84,
  "chunk": 6,
  "view": [0,-9,4],
  "far": 28,
  "prototypes": [
    {"id":"fir","recipe":{"v":1,"seed":24681,"make":{"pine":{"height":5.8,"tiers":6}}},"lod":[800,480],"distances":[10,20]},
    {"id":"post","program":"pillar:b.25 .25 2@z1","colliders":1}
  ],
  "ground": {"first":[-1,-1],"grid":[2,2],"cells":16,"size":12,"base":0.6,"relief":2,"plaza":2.5,"collision":true},
  "place": [{"id":"post","at":[0,0,0],"snap":true,"yaw":32,"scale":1.1}],
  "scatter": [{"id":"fir","rect":[-11,-11,11,11],"count":40,"scale":[0.7,1.3],"spacing":2.4,"snap":true,"exclude":[[-2,-10,2,2]]}]
}
```

Save the JSON and pass its filename after `world`, or supply `-` for stdin. The CLI accepts at most 8 MiB of UTF-8 input. Paths inside the job are never opened. Unknown fields fail. Use dot decimals.

| Field | Meaning |
| --- | --- |
| `seed` | Unsigned 32-bit integer for distribution and tiled ground. Each [recipe](generate.md) has its own seed. |
| `view` | Camera position in metres, Z up. Coordinates within ±1,000,000. |
| `chunk` | XY cell width in metres from 0.25 to 65,536. Transformed model centres are rounded down to integer cell coordinates, also for negative values. |
| `far` | Distance cutoff in metres from 0.01 to 4,000,000. A group at or beyond this distance is hidden. |
| `prototypes` | Unique `id` of 1–64 ASCII letters, digits, hyphens or underscores. Choose one inline `program` string, `model` document or `recipe` object. Each prototype needs a placement. |
| `place` | List of `id` and `at` with XYZ position. Optional `yaw` in degrees around +Z, positive uniform `scale` in 0.001–1,000 and `snap` to ground. |
| `scatter` | List of `id`, `rect` as `[xmin,ymin,xmax,ymax]` and positive `count`. Optional scale interval, `z` offset, `snap`, up to 32 exclusion rectangles and `spacing`. Random rotation covers one turn. |
| `ground` | Optional rectangle of adjacent [terrain](generate.md) tiles with `first` tile index, `grid` tile counts and common `cells`, `size`, `base`, `relief` and optional `plaza` radius. Set `collision` for a fixed height grid per tile. Optional `lod` and `distances` apply to every tile. |

`snap` adds terrain height under the anchor to its Z coordinate. The interpolation follows the diagonal in the original two triangles of each cell. The footprint of a wide model may still cross a slope. Lower detail ground can depart from the original surface inside each tile. `spacing` is zero or 0.01–65,536 metres between anchors in **one scatter entry**. It does not test the space occupied by other entries or the model's canopy. Use `exclude` for paths. If 32 attempts per requested anchor plus 16 extra attempts are exhausted, the whole job fails cleanly.

To bake relief on an instanced prototype, set `"atlas": 512, "bake_normals": {}` on it. The original model supplies the surface for every level. For a separate source, use an inline model as `bake_normals.high`. The optional `cage` (metres) and `max_miss` (fraction) belong inside `bake_normals`. The [projection guide](sculpt.md) explains the quality gate. The packed previews rotate each tangent frame with the placement.

A prototype can provide an inline `look`, `lod`, `distances`, `colliders`, `keep`, `border` and one of `texture_size` or `atlas`. The [asset checks](game.md) use a 192-pixel reference in four views, a 6% per-part volume tolerance, 8% silhouette tolerance and 10% sampled colour RMS tolerance. The first mesh is always complete. At most seven decreasing caps follow. A missed threshold returns exit 4 with the prototype id and writes no directory. Unknown inputs and capacity errors return 2. File errors return 3. No directory is replaced.

## Grounds with soils and grass

A cover turns the terrain into soils that blend by slope, height and slow noise, with loose stones and grass where they belong:

```text
ground size=50 grid=4,4 relief=5 cover=meadow
path -100,-30 -20,-12 0,0 30,100 width=2.4
path 0,0 40,-14 100,-10 width=1.6 kind=planks
```

| Line | Meaning |
| --- | --- |
| `ground ... cover=meadow` | `meadow forest earth gravel sand snow rock mud moor straw slabs cobbles dunes swamp coast ash`. `season=summer\|autumn\|winter`, `grass=0..3` and `flowers=0..3` change the amount. Collision is always on, cells are below a metre where the budget allows it, and `first` centres the grid. |
| `path x,y x,y ...` | A smooth way through 2 to 64 points, `width=2` and `kind=earth\|gravel\|cobbles\|slabs\|planks`. It is level from side to side and worn a few centimetres into the ground. `scatter` keeps clear of it, wherever the line stands. One ground takes up to 128 paths with two soils, planks lie on earth. The kinds [`cobble`, `flagstones`, `stepping`, `boards` and `pebbles`](#ways-of-single-stones) are modelled. |
| `biome ... ground=forest` · `landscape ... ground=meadow` | The same soils for an area. A biome passes its season on, `landscape` takes `season=`. |
| `mat Floor ground=straw` | Soils in world metres on any shape. `hall` in the stone style and `cave` take `floor=straw`. |

### Ways of single stones

Five more kinds of `path` have real stones or boards with gaps between them, for places where somebody walks. The painted kinds stay as they are.

```text
path -60,-9 -12,-4 24,-6 60,-4 width=4 kind=cobble kerb=true ruts=.5
path from=Inn -6,-3 width=1.8 kind=flagstones
path 16,-4 18,8 14,24 width=2.8 kind=earth ruts=.7
```

| Option | Meaning |
| --- | --- |
| `kind=cobble` | Rows of set stones across the way, worn round, with earth and small weeds in the joints |
| `kind=flagstones` | Large broken slabs that fit into each other |
| `kind=stepping` | Single flat stones a step apart, the grass grows between them |
| `kind=boards` | Boards with nails on bearers |
| `kind=pebbles` | Gravel with loose stones on top |
| `kerb=true` | Long stones along both rims, also beside painted kinds. They leave openings where another way joins |
| `ruts=0..1` | Two tracks of wheels, 1.4 m apart. In `earth`, `gravel` and `pebbles` they are pressed into the soil and turf grows between them. In `cobble` and `flagstones` the stones sink |
| `wear=0..1` | From new (0) to old (1): gaps, missing stones, tilted boards and weeds. Default 0.4, needs a kerb or a modelled kind |
| `detail=hero\|standard\|blockout` | Facets of the stones. In an area it follows `quality` |

Where ways meet, one goes through and the others are cut along its rim: boards before stones, stones before paint, a way that ends there gives way, then the wider one. The ground below a modelled way is level a little beyond its rim. Its stones stop at water and end in a straight row, at a door below its step. They are part of the ground: feet stand on the terrain a few centimetres below their tops, they have no collision of their own and `--tiles` keeps them in the main scene. In Godot the full stones reach about 15 m, simple ones 70 m, and further away the soil shows its painted stones.

Grass leaves out paths, water, steep rock and the inside of models. Native pictures show tufts up to 95 m from the camera. They are not part of the GLB files, whose ground has a plain picture instead. The Vulkan renderer shows the same soils and grass as the CPU.

The Godot export adds `ground.gdshader`, textures with their `.import` files and the node `Grass`. Keep all files together. `Grass` has `enabled`, `density`, `reach`, `wind`, `shadows` (off, the grass then casts none) and `benders`, up to four nodes that press the blades down. Blades become fewer and wider with the distance, take on the colour of the ground and end at `reach`. Where a blade is as thin as a pixel, its own light and shade fade, so a meadow stays calm while the camera moves. MSAA 4x suits it best. TAA is calm too, but softens near blades. The engine knows how the wind moves the blades, but not how `benders` do. All parts work in Forward+, Mobile and Compatibility. A world may be moved, but not turned or scaled, because soils and grass count in metres of the world.

In a world job the same settings are `ground.dress` with `cover`, `season`, `grass`, `flowers` and `paths` (`points`, `width`, `kind`, `kerb`, `ruts`, `wear`, `detail`). `ground.dips` lowers any terrain below water: `outline` of the shore, `level`, `depth` and the width of the `bank`. `ground.hills` raises it: `at`, `yaw`, `top` as width and depth, `level` and `slope`.

## Files and measurements

| Output | Use |
| --- | --- |
| `source.json` | Editable input, including inline programs and recipes. Review it before sharing the whole directory. A supplied preview look is copied to `studio.json`. |
| `world.glb` | All objects at full resolution, parented by chunk. Multiple glTF nodes can reference one mesh. Parts using the same material form a single indexed surface. Per-part editing stays in the source. |
| `view.glb` | Static camera selection. Omitted if the view has no active groups. It can be larger than `world.glb` if several levels of one model are in use. |
| `library.glb` | One named mesh per prototype and level, including all of their materials. Identical encoded images with matching wrap mode are shared. |
| `world.json` | Bounds, resource counts, camera, selected levels, quality measurements, collision shapes and ranges in the placement file. |
| `placements.bin` | Five little-endian 32-bit floats per placement in Theo order, X, Y, Z, yaw in degrees and uniform scale. `first` in each batch is a zero-based record index. |
| `world.tscn`, `world.gd` | Optional Godot 4 consumer for `library.glb`. These three files suffice at runtime. |

The geometry counts have different meanings. `full.triangles` counts every instance. `full.resources.stored_triangles` counts each referenced mesh once. `stats.triangles` includes the complete level library. `expanded_geometry_bytes` models separate copies of the packed vertex and index arrays only. `mesh_payload_bytes` counts vertex records, working u32 indices and encoded maps in the library. It excludes allocator, process, scene graph and renderer overhead. `lru16_before` and `lru16_after` simulate vertex reuse for a 16-entry LRU cache. Theo keeps a triangle reordering only if that estimate improves. These are not measured GPU timings. `--stats` adds process-internal microseconds to stdout only.

Batch distance is the distance from the local camera to the enclosing sphere of the transformed batch bounds, clamped to zero inside. The switch uses the last threshold at or below this distance. Larger chunks reduce the number of groups but may keep distant instances detailed. Distance selection does not test the camera frustum or occlusion. The renderer traces each ray through a top-level hierarchy of placements and one local hierarchy per used mesh. No expansion into an independent triangle array per instance is needed. A preview `look` sets target, lights, samples and pass. Use the job's `view` for the eye. The `id` pass uses the **one-based** placement record id stored as `extras.theo_id` on the GLB node.

## GPU preview

Use `--preview --device gpu` to accelerate primary, shadow, atmosphere and bounce rays. Repeated placements share one bottom-level structure per prototype. The top-level structure stores transforms. The same layout, camera and material bindings feed CPU and GPU rendering. Geometry construction, culling, file export and the final image filters run on the CPU. To allow CPU fallback, use `--device auto`. See the [rendering guide](gpu.md) for diagnostics and work limits.

## Work sharing

In 1.1, independent single-level models can be checked and packed in parallel after preflight. A batch holds up to 400,000 input triangles, 4,194,304 source texture pixels and 4,194,304 atlas pixels. Since 1.3, larger eligible libraries use a series of batches in input order. A single oversized model, recipes, v3 graphs, booleans, custom high meshes, texture resize jobs and simplification use the incremental path. Model order, material bindings and diagnostic order remain stable. `THEO_JOBS` limits the shared modelling pool to the requested worker count, capped at 32 and the machine's available parallelism. The default cap is 16. The look's `threads` controls rendering separately.

If every batch is visible at level zero, the two layouts are identical. Theo writes separate copies of the GLB and, when requested, the PNG. The preview report includes `view.preview.reused_from` and `time_us.preview_view` is zero. Any lower level or culled group triggers a fresh view. An empty view has no view image.

For procedural detail, emission and transmission, use the [material settings](profiles.md) on the prototype. Atmosphere, bloom, contrast and lights belong in the preview look. Exported GLBs carry material extensions. Keep the look files for native shading.

## Limits

Up to 4,096 prototypes including ground tiles, 200,000 placements, 4,096 occupied chunks, 65,536 batches and 65,536 requested collision shapes. The complete library holds at most 8,000,000 triangles, a single model 1,000,000, and 640 MiB of packed working payload. The total full-detail count including every placement is limited to 1,000,000,000 triangles. Preview textures are limited to 32 Mi texels for the selected mesh set. Counts, references and scatter constraints are checked before modeling. Bounds-dependent checks and exact geometry sizes follow as models become available.

### Large worlds

A castle of 160 rooms in 600 x 600 m of meadow, a cave of 300 m and a landscape of 2 km with sea, lake and river fit into one script. `--stats` shows how much of each limit a world uses, an error at a limit says what to change.

| World, `--godot-only` | Time | Memory | Files |
|---|---|---|---|
| Castle of 40 rooms, 400 x 400 m of meadow | 5 s | 220 MB | 52 MB |
| Castle of 60 rooms, 400 x 400 m of meadow | 9 s | 230 MB | 57 MB |
| Castle of 160 rooms, 600 x 600 m, `quality hero` | 10 s | 345 MB | 83 MB |
| Hall of 40 x 80 m | 0.6 s | 25 MB | 2 MB |
| Cave of 300 x 300 m, `quality hero` | 0.6 s | 50 MB | 3 MB |
| Landscape of 1 x 1 km | 2 s | 57 MB | 12 MB |

Measured with 16 workers on a busy desktop. Rooms of the same size and style share their models, so ten different sizes cost more than a hundred equal rooms.

## Optional Godot 4 import

Copy `world.tscn`, `world.gd` and `library.glb` into one project directory. Allow import to finish and instance `world.tscn`. A script creates a [MultiMesh](https://docs.godotengine.org/en/stable/classes/class_multimesh.html) per spatial batch at run time, changes its mesh reference as the camera moves, and hides distant batches. Trees and other large plants more than 100 m away share one draw per model in squares of 128 m. The edge of a forest of 3,000 trees then needs about 1,800 instead of 6,000 draw calls. `gather = false` on the world node keeps one draw per batch. For smooth edges, set `rendering/anti_aliasing/quality/msaa_3d` to 4x: in a village at 1440p it halved the flicker of roofs, twigs and grass for 0.4 ms on a fast graphics card. TAA costs about the same and blurs grass and walls in motion, FXAA is the cheapest. Keep the world root at unit scale for metre-based thresholds. Rotation and translation of the root are supported. In an area of more than one place, a furnished building of a script is one model without the contents of its closed rooms from 35 m on, and a simpler one from 90 m on. Equal buildings share both. Its doors, chests and lamps stay things to use up to 90 m. `middle` and `reach` change these distances, but details can show when they are smaller, and 0 for both always draws all parts. Its open windows show [pretended rooms](#rooms-behind-distant-windows). One body casts the shadow of the whole building. Things in closed rooms cast their own within 8 m of the camera, and things in the open within a hundred times their size. Things of three or more materials in the open cast it with a body of one surface as well. `automatic = false` and `select_local(Vector3(...))` enable manual selection. Static collision stays active at all distances. The levels remain resident. This scene does not include player logic, a sun or a camera. [Lamps](areas.md#lamps-in-the-game) of a script are part of it.

### Rooms behind distant windows

The lamps of a scene end about 60 m from the camera and the simple model of a building has no contents, so its open windows and doors would be dark holes from there on. A shader draws a room behind them instead. For each pixel it follows the view into a box as large as the real room and shows its walls, floor and ceiling in their mean colours, a table, cupboards, shelves and hangings, lit by the strongest lamp of that room. A dark room stays dark. No model, texture or script line is needed, every closed room of a [building](areas.md#rooms-that-belong-together) gets it when the scene has simple models, also in tiles. The box of a [round room](areas.md#round-rooms-and-towers) has as many walls as the room. A closed door stays in front of it. Where a stepped ceiling or a roof leans into the room, the box ends below it. A room without a roof, or one that would still cover a wall, keeps its real walls and contents in the simple model instead.

The pretended room replaces the real one gradually between 28 and 35 m, nearer if `middle` or the `distance` of the lamps is smaller. Up to there nothing changes. It follows `enabled`, `energy` and `switch` of the node [`Lights`](areas.md#lamps-in-the-game), and the ambient light of your game. The furniture is made up: it does not repeat what stands in the room. `windows = false` on the world node switches all of this off. On a fast graphics card a village of 100 houses at 2560 x 1440 with 4x MSAA took less than 0.05 ms more.

### Marks and patrols

[`marks` and `mark`](theoscript.md#marks-for-the-game) lines become the node `Marks` in `world.tscn`, also in a scene with tiles. It draws nothing.

| Node | Groups | Metadata |
| --- | --- | --- |
| `Marker3D` `Start`, `Enemy1`, `Treasure1` ... | `theo_marks` and `theo_start`, `theo_enemy`, `theo_camp`, `theo_treasure`, `theo_point`, `theo_rest` | `kind`, `difficulty`, and where they apply `building`, `room`, `site`, `camp`, `route` |
| `Path3D` `Route1` ... | `theo_marks` and `theo_route` | `kind`, `around`, `closed`, `difficulty`, `enemy`, `waits` |

```gdscript
for place in get_tree().get_nodes_in_group("theo_enemy"):
    var enemy := ENEMY.instantiate()
    add_child(enemy)
    enemy.global_transform = place.global_transform
    if place.has_meta("route"):
        enemy.follow(place.get_parent().get_node(place.get_meta("route")))
```

The front of a mark is +Z, as for the models of Theo. The curve of a route lies on the ground with the clearance of a person on both sides. `waits` holds pairs of the number of a curve point and seconds to stand there. A closed route repeats its first point at the end. [`patrol.gd`](../examples/godot/patrol.gd) lets a `CharacterBody3D` walk one, copy it into your project as a start.

Theo writes no navigation region. For enemies that leave their route, bake one in Godot from the collision of the scene, so that it fits the size of your figures. In a scene with tiles only the walls near the camera are solid.

### Things to use

A scene with doors or [`usable` models](theoscript.md#parts-that-move-and-burn) also gets `use.gd` and a node `Use`. It holds one node per door, chest, lamp, fire, seat or bed, all in the group `theo_use`. Each moving part is an `AnimatableBody3D` at its hinge, whose collision moves along. Theo adds no key and no player.

```gdscript
var hit := ray.get_collider() as Node
if hit and hit.get_parent().is_in_group("theo_use"):
    hit.get_parent().use()
```

| Member | Meaning |
| --- | --- |
| `use()` | Opens or closes, lights or puts out |
| `open()` `close()` `set_open(true)` | Softly, or at once after loading a game |
| `switch(false)` | Puts out light, glow and flames |
| `is_open` `lit` `locked` `kind` | State. A `locked` door does not move |
| `moved(open)` `switched(on)` | Signals. `moved` comes when the leaf stands still |
| `places()` | `Marker3D` nodes to sit or lie. Their -Z is where the person looks |

A game may put its own script in the place of `use.gd`, with the same exported values. Far away, houses show closed doors. With `--tiles`, a tile that was unloaded comes back with closed doors, so keep the state in your game if it matters.

### Tiles for a large area

```sh
theo script area.ths -o out/area --godot-only --tiles 250
```

`--tiles METRES` splits the scene into squares of 50 to 2000 m. Theo builds and checks the area as a whole first, so nothing changes at the edges, and a building stays in one piece. `world.tscn` keeps the ground, the soil of fields, grass, water, lamps and rooms. Their models lie in `land.glb`, all others in `library.glb`, so moving a house changes neither the library nor any tile without it. The node `Tiles` reads the `tile_*.tscn` files around the camera in the background and adds them in small portions. Copy all files into one directory.

| Property of `Tiles` | Meaning |
| --- | --- |
| `budget` | Milliseconds that a frame spends on new and old tiles, 1.5 by default. |
| `margin` | Metres by which a loaded tile stays longer. |
| `ahead` | Metres that the camera can go while a tile is read, 200 by default. The entry `reach` of each tile contains them. |
| `automatic`, `eye` | Without `automatic`, tiles load around `eye` in place of the camera. |

From 160 m on things have a simple form: one surface for a whole house or tree, with the mean colour of its patterns in each corner, houses on a grid of 20 cm, fewer and larger needles on a fir. `far.glb` holds these forms. The main scene draws them in place of every tile that is farther away or not yet loaded, up to `far` of the world, with the [pretended rooms](#rooms-behind-distant-windows) behind the windows. A tile takes over before its nearest thing leaves the simple form, so nothing appears, disappears or stands there twice. Models with pictures keep their last level. With `small = 0` or `full_detail` on the world node there are no simple forms and all tiles within `cutoff` load.

Walls and furniture become solid within 150 m of the camera, the ground everywhere. Its collision consists of height maps, finer around houses, and of triangles only beside the opening of a stair. It stays within 1 cm of the drawn ground. The signal `loaded(tile)` reports a finished tile, `settled()` of the root node is true once all tiles in reach are there. `complete(metres)` of `Tiles` asks for the nearest ones only, for example before a player appears somewhere else. `python tools/theo.py walk area.ths --tiles 250` checks such an export, its walker and `tools/engine/pace.py` wait for the tiles around them.

### Several areas side by side

`origin=X,Y` in the first line gives an area its place in a larger world, in metres. Everything else in the script still counts from the middle of its own ground. Export each area with `--tiles` into a folder of its own, then join them:

```sh
theo script west.ths -o out/world/west --godot-only --tiles 250
theo script east.ths -o out/world/east --godot-only --tiles 250
theo join out/world
```

```text
world West seed=5
landscape 1000,1000 relief=9 edge=open ground=meadow
```

```text
world East seed=5 origin=1000,0
landscape 1000,1000 relief=9 edge=open ground=meadow
```

`theo join` writes `world.tscn` and `stream.gd` beside the areas. The node `Areas` works like `Tiles` one step higher: it reads an area 200 m before it comes into view, frees it behind the camera and frees its models once no tile needs them. All nodes together keep to one `budget`. `Areas.settled()` and `Areas.complete(metres)` ask through to the tiles. Run `theo join` again after adding an area or moving one, not after other changes.

Ground, grass and the patterns of the soil go on across a border when both areas have the same `seed`, `relief`, `cover` and size of the ground, and `edge=open`. Then the heights agree within a millimetre. The distance between two areas must be a multiple of the ground's cells, their width always is. Trees, stones and other things of chance stand differently in each area, and with an `origin` the cover reaches the border. Some things need care:

* A river crosses a border when both scripts name its whole course with the same `seed`, each in its own coordinates. Ending it at the border leaves a step in the bed.
* Paths, buildings and lakes belong to one area. Keep them about 20 m from a border, or end a path straight across it in both scripts.
* Each area has models of its own, also when two scripts build the same ones.

Materials with a `detail` pattern and without a baked atlas receive their structure from one shared shader in `world.tscn`: colour, roughness, normals, moss, wear, wet edges and [traces of use](surfaces.md#patterns-and-traces-of-use), as in Theo's own renderer. It needs no image file and is complete in the first frame, `settled()` on the world node is true at once. Only moving water patterns and transmission stay plain. Give your own materials by name in `materials` on the world node, or set `surfaces = false` for plain ones.

For compact export without the Godot files, omit `--godot`. The [measurements](ergebnisse-0.9.md) include an independent Blender import, a Godot camera replay and process memory.
