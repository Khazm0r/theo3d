# Theo3D changes

This file follows the command line and file formats. Earlier measurements and design decisions remain in [the project history](docs/roadmap.md).

## 1.5.0

[Patch Notes auf Deutsch](docs/patchnotes-1.5.0.md)

The largest update so far. Theo now builds whole places to live, fight and explore in.

### Villages, walls and ruins

* `village` and `town` make a whole place in one line: streets that follow the ground, furnished houses for different trades, a market, a church with its graves, gardens, farms and fields, in a town also a wall with gates. The answer counts what was asked for and gives the reason for what found no room.
* `barrier` builds walls, fences, palisades and hedges along points, with gates, towers and corners at any angle.
* `ruin=0..1` lets walls, halls, buildings and towers fall into believable ruins.
* Ruins are solid only where something still stands. Floors, stairs and furniture fall together, and the answer names the rooms that are lost.

### Dungeons and towers

* Round rooms and towers with winding stairs you can walk (`tower`, `sides=`), whole dungeons in one line (`dungeon style= rooms= seed=`), and furniture for crypts, shrines and prison cells.
* The way into a dungeon fits its style and surroundings, or is chosen with `gate=house|steps|vault|arch|tomb|barrow`.
* Dungeons stay below the ground on hills and beside lower buildings: they go deeper where needed, or the message names the line.

### Landscapes, trees and plants

* `landscape W,D kind=desert`, `swamp`, `coast` or `volcano`, with their own ground, plants, light and sky, and `water=lava` for lakes and rivers of lava.
* `hill X,Y height= top= slope=` raises hills and hollows that everything below it in the script stands on.
* Coasts have closed cliffs, firm beaches, and groups of bushes, tall grass and wind-bent trees.
* Forest trees `spruce`, `scots_pine`, `oak_tree`, `beech` and `linden` with seasons, snow, wind and three far forms, and whole forests with `cover=spruce|pines|leafy|mixed`. Light now shines through leaves in Godot.
* Scattered trees keep a distance that suits their crowns, also from trees, rocks and fences of other lines. `groves=` gathers them in woods, `where=` chooses their places and puts them on the ground. The answer says how many found room and why.
* Plants by name: bushes, ferns, flowers, palms, birch, willow, cacti, reeds, mushrooms, vegetables and more, with their own forms for the distance. `field` ploughs a piece of land along the terrain and plants wheat, corn, vines and other crops.
* Grass is calmer while the camera moves, and the meadow ends in the colour of the ground.

### Ways

* `path` has modelled kinds `cobble`, `flagstones`, `stepping`, `boards` and `pebbles`, with `kerb=true`, `ruts=0..1` and `wear=0..1`. Crossings, forks and door steps join cleanly.

### Things to use

* Doors that open (`doors=true`, `put door`) in all eleven styles, chests with lids, lamps and fires to switch, seats and beds with places (`interactive`), and `usable` lines for own models.

### Places for a game

* `marks` finds reachable places for the start, enemies, camps, treasures, points of interest and rests, with patrol routes, and `mark` sets single ones. In dungeons and large buildings each room gets one enemy before a second, the entrance stays calm and a treasure lies at the goal. Godot gets `Marker3D` and `Path3D`, `--review` draws a plan of each storey.

### Checks

* `--check` notices things in odd places, such as a gravestone in a bedroom, a bed under the open sky or a shelf that faces a wall. `site` names open places, `fits` says where a model belongs, and `odd=true` keeps what is meant so.
* It also finds doors and lids that hit something or close the way.
* New findings: `buried` for plants and stones below the ground, `floating` for trees that hang in the air, `flooded` for cellars under water, `steep` for hills too steep to climb, `exposed` for dungeon rooms that show above the ground.

### Large worlds and speed

* `origin=` and `theo join` put several areas side by side and stream them as one. Houses, rocks and trees stay visible while their tile is not loaded.
* An open script checks and exports only what changed, houses are built on all cores, and finished parts are kept for the next start (`THEO_CACHE`). Results stay byte for byte the same.
* Windows of distant buildings show a lit room instead of a dark hole. `windows = false` on the world node switches it off.
* A world of 1000 x 1000 m with a village of 40 furnished houses, a castle ruin, a dungeon and about 1,500 trees is checked in about 10 seconds and ready for Godot in about 14 (Ryzen 9 7950X, nothing kept from before). A world can hold 4,096 models and 128 MiB of written-out script, and `library.glb` stores equal parts of different models once.
* Streets of villages and towns need about a quarter to a half of the draw calls in Godot, and wide forests far fewer. The ground far away no longer shows a repeating stripe pattern.

## 1.4.3

[Patch Notes auf Deutsch](docs/patchnotes-1.4.3.md)

This version is about large areas and speed. A village of 100 furnished houses on 1000 x 1000 m now fits into one script.

### Large areas

* Equal parts are shared between all buildings of a scene. Up to 1,024 buildings shape the ground, and rooms are furnished on all cores.
* `landscape` grows its trees and rocks with the area, up to 15,000 trees and 3,000 rocks (1,200 and 500 before). Landscapes that ran into the old limits get more of them.
* Every room of a large village is lit. So far a scene had 160 lamps, and the rooms after them stayed dark. A `glow` line outside a model places a single light.

### Speed in Godot

* Buildings more than 90 m away are drawn as one simple model each.
* The scene looks at a group of things again only when its detail can change.
* Together the village with 100 houses takes 3.2 instead of 14.5 ms per picture, and 7.1 instead of 39.9 ms in the slowest hundredth (2560 x 1440, RTX 4080 Super).

### Pictures

* Without `--device`, pictures with more than about a second of work go to a graphics card with ray queries. Short ones, and all without such a card, stay on the CPU. Both agree closely but not in every bit. Name `cpu` where the bits matter.

## 1.4.2

[Patch Notes auf Deutsch](docs/patchnotes-1.4.2.md)

This version refines what 1.4.0 brought. Rooms with `furnish=` look different after the update, those of a station most of all.

### Rooms and furniture

* `furnish=bath` is new: tubs, wash stands with mirrors, towels and moving water in all eleven styles, showers in a station, and a bath house around a pool from about 42 m² on. `auto` finds it by names such as `Bad`, `Bathroom` or `Therme`.
* Kitchens look lived in. The main table stands by the fire, food stands together, tables and counters carry piles of plates, jugs and bowls, and large kitchens get a second fire.
* Shelves hold what fits their room: books and scrolls in a study, food and dishes in a kitchen, jars and bottles in a store, tools in a workshop, linen in a bedroom. Neighbours differ clearly.
* `style=station` furnishes rooms as on board, with consoles around a display, computers, bunks with lockers and labelled freight. `furnish=auto` makes the largest room without a word the bridge.
* Boards with pans hang on flat walls only, and a throne faces the way in.

### Buildings

* The sides of stairs are built like their style, with panels, arches, boards, stone courses or ribs. Seven styles have a rail of their own, and stairs of timber and nordic houses are wood.
* Stairs to a smaller room above or below stand near a wall and out of the line from the entrance where that leaves every way open. Tables in large rooms leave a way along their rail.
* Dwarven halls have pale corner stones and bowls of embers at the ends of their aisles. The bowls count as lamps, `lamps=0` leaves them out. End walls of the underworld carry great bones.
* Ribs of an underworld cellar no longer come through the floor of the room above.

### Surfaces and speed

* Hewn stone, blocks and rock have fine grain up close instead of blurred pits.
* Iron, steel, copper, brass and gold catch the light in rooms and outside, the same in Godot and in the preview. Iron is no longer nearly black.
* Elven rooms have 25 to 33 % fewer triangles, station rooms about 24 %, tents, beds and seats 6 to 10 %, jugs and candles in `quality hero` about a fifth.

### Tools

* The window of `walk`, `godot` and `pace.py` leaves the focus where it is, so you can work on while Godot runs.

## 1.4.1

[Patch Notes auf Deutsch](docs/patchnotes-1.4.1.md)

### Buildings and furniture

* Furniture no longer cuts off a part of a small room, shelves do not stand in front of each other, and stacked crates and rugs do not overlap. Furniture in caves follows the uneven floor. Some pieces of rooms furnished with 1.4.0 stand elsewhere now.
* `furnish Hall` furnishes every room of that name that has no word of its own, not only the last one.
* Pitched and vaulted roofs of factories and stations lean on higher rooms and no longer cut through their windows.
* Stairs beside a column always leave a way past.
* Paths no longer run into a wing of the house when a cellar is wider than the rooms above it.
* Oaks of `biome ancient_forest` keep their roots out of buildings.

### Light

* Lamps keep more distance from the wall of rising stairs, which burned out to white.
* `lighting golden_morning` throws no round patch of light on buildings and landscapes. `shaft=true` still adds the beam.

### Check

* `doctor --against docs/1.4.1/doctor.json` reports `"ok":true` on a matching computer. The reference of 1.4.0 always gave `false` with `calibration`, although models and pictures matched.
* Buildings that stand in each other are reported with their names.
* Gaps that a person fits through, things on boards and painted floors, and the tops of beds and chests are no longer reported.

## 1.4.0

[Patch Notes auf Deutsch](docs/patchnotes-1.4.0.md)

The finished download is for Windows only.

### Buildings and furniture

* `building` ... `end` joins halls to a house: `room Kitchen 8,8,4 right=Hall`, also `above` and `under` with stairs, `corridor`, `link` and `entrance`. Walls, doorways and stairs come by themselves, equal parts are shared. `put table 2,1 in=Kitchen` places things in a room. [Rooms that belong together](docs/areas.md#rooms-that-belong-together)
* Buildings are finished outside in all eleven styles, with facades, roofs, entrances and doorways of their own: [castles and country houses](docs/areas.md#castles-and-country-houses-from-outside), [timber, nordic and elven houses](docs/areas.md#timber-nordic-and-elven-houses-from-outside), [dwarven and underworld halls](docs/areas.md#dwarven-and-underworld-halls-from-outside), [temples and desert houses](docs/areas.md#temples-and-desert-houses), [factories and stations](docs/areas.md#factories-and-stations). `base=1.2` puts a temple or desert house on a base with steps.
* A `building` below a `ground`, `biome` or `landscape` line stands on the terrain. The ground becomes level around it, cellars and stairs open it for the picture and for collision, plants keep out, and `path -10,-70 to=Keep` ends at the door. [Buildings in a landscape](docs/areas.md#buildings-in-a-landscape)
* 33 pieces of furniture such as `table`, `bed`, `shelf`, `stove`, `jug` and `tent`, each in all eleven styles. A single piece follows the style of its room, and `put chair front=table` faces the table.
* `furnish Hall tavern` or `furnish=auto` on a building fills rooms, halls, caves and camps with furniture and keeps doors, stairs and seats within reach. [Furnish a room](docs/areas.md#furnish-a-room)
* `style Frost from=castle` defines an own style for halls, buildings, single rooms, caves and furniture with `palette=`, `tint=`, defaults and single materials by role. Collections (`.thlib`) carry styles, `library sheet` draws one and `library list` without a file names the built-in ones. [Your own style](docs/areas.md#your-own-style)

### Landscape, water and surfaces

* `ground ... cover=meadow` and eleven more covers bring blended soils, grass, flowers and loose stones, `path` lays ways of earth, gravel, cobbles, slabs or planks, and rooms take `floor=straw`. Godot gets matching shaders and grass with wind. The graphics card and the CPU render the same picture. [Grounds with soils and grass](docs/world.md#grounds-with-soils-and-grass)
* Water in one line: `lake`, `pond`, `sea`, `canal`, `basin` and `river … course=x,y|x,y`. Each digs its own bed with a shore that varies, and the ground gets finer along it. In Godot the game export gets moving water with depth, current, foam, spray and `water_at(point)`. [Water in one line](docs/areas.md#water-in-one-line)
* Twelve new surface patterns such as `detail=wood`, `planks`, `tiles`, `plaster`, `marble` and `metal`, and `age=.5` for worn edges, dirt, streaks, rust, dust and cracks. Godot shows all patterns without baking, complete in the first frame. [Patterns and traces of use](docs/surfaces.md#patterns-and-traces-of-use)
* `cut CENTER SIZE` in a model takes a box out of the shapes above it. [Shapes](docs/theoscript.md#shapes)

### Light and Godot

* Light arrives in the game. `--godot` and `--godot-only` write the lamps of a script as Godot lights. `glow` inside a model lights every placed copy, `prefab ID lamp lit=true` lights the catalog lamp, `flicker` moves a flame calmly. A look takes 256 lights instead of 8. [Lamps in the game](docs/areas.md#lamps-in-the-game)
* Buildings stay fluent in Godot: nothing is drawn behind closed walls, batches follow the rooms, and lamps keep their finished shadows while you walk. [Large buildings in Godot](docs/areas.md#large-buildings-in-godot)
* Every receipt also checks the finished area: rooms nobody reaches, tight or low passages, steps, holes, dark rooms, things in the air or in a wall, flickering faces and heavy scenes, each with place, line and advice. [Check a finished area](docs/check.md)
* `python tools/theo.py walk AREA.ths --godot EXE -o NEW` walks through an area with a real body, takes pictures and measures frames. `tools/engine/walk.py`, `pace.py` and `settle.py` do single parts of it for an export. Tests in Godot are silent.

### Limits and guides

* Larger worlds: 1,024 models instead of 128, 2,000,000 stored triangles, 32 MiB of expanded script, 32,768 collision shapes and waterfalls far from the origin. A reached limit says what to change. [Large worlds](docs/world.md#large-worlds)
* Collections also accept models with `cavern`, `gorge` and `ridge`.
* Tested recipes for sails, cloth, ropes, snow, fur, mountains and for measuring a concept picture. [Techniques](docs/techniques.md)
* New examples: [a keep](examples/script/keep.ths), [a castle in a valley](examples/script/hillside.ths), [a furnished hamlet by a lake](examples/script/lakeside.ths) and [three own styles](examples/styles).

### What changes for existing scripts

* Halls in all eleven styles use the new surface patterns and look different. Their size and shapes stay the same, only the domes and lamps in the ceiling of `temple` are drawn anew.
* Exports of scenes with lamps contain these lamps. `--no-lights` writes the earlier files.
* A `river` with `course` or `depth` is the new river. All other `river` lines build the same models as before.

## 1.3.7

[Patch Notes auf Deutsch](docs/patchnotes-1.3.7.md)

* Ready-made downloads for Windows, macOS and Linux. Unpack and run, without Rust or a compiler. `python tools/theo.py` uses the executable in the unpacked folder. [Download](README.md#download)
* TheoScript builds large spaces in the size you name with `hall`, `cave`, `canyon` and `landscape`. New shapes `cavern`, `gorge` and `ridge` make the rock and can be used in your own models. [Large spaces in one line](docs/areas.md#large-spaces-in-one-line)
* `hall` takes `style=castle|temple|industrial|timber|elven|dwarven|desert|station|nordic|underworld`. A style sets materials, shapes and defaults. `stone` stays the default. `roof=pitched` gives these styles a pitched roof.
* `cave` and `canyon` take `style=ice|lava|moss|sandstone|limestone|dune|crystal|abyss`.
* New texture pattern `brick` with bricks of the same size on every part.
* A `mat` before the first space of a style replaces its material.
* Rock is finer and smoother. Pillars and hanging stones have grooves and lumps instead of flat sides.
* Godot exports carry the fine structure of stone, earth, bark and rusty metal, and give the ground of a scene one. Up to now only the plain colour arrived there. `surfaces = false` on the world node switches it off. [Godot import](docs/world.md#optional-godot-4-import)
* Repeating textures are exported with mipmaps, so distant bricks no longer turn into a coarse grid in Godot. `brick` also runs around cylinders and spheres in whole bricks.
* Caves and canyons have smaller collision boxes along the foot of their walls and leave more of the visible floor free. Mountains and hills around a `landscape` begin with a steep foot where a player stops.
* `plan room` measures walls with a row of windows more reliably. Up to now it could call them open.
* `--review --concept PICTURE` and `theo concept A B -o SHEET.png` put a PNG, JPEG or WebP concept beside the result, with outlines, a light map and a short list of differences. [Compare with a concept](docs/concept.md)
* `python tools/theo.py godot AREA.ths --godot EXE -o NEW` takes a picture of an area in an empty Godot 4 project and compares it as well.
* The receipt of `--godot-stage` names the picture `size`.
* Place models beside each other without calculating: `put Jug on=Table`, `put Crate right=Crate gap=.1`, also `left`, `front`, `behind` and `under`. Theo measures the real models, including yaw, scale and variants.
* `grid` and `ring` place regular rows and circles. Copies on a ring face the middle.
* `repeat N by=V turn=DEGREES` ... `end` repeats a whole group, for example table, chairs and jug, or the steps of a spiral staircase. Blocks can be nested. [Example](examples/script/market.ths)

## 1.3.6

[Patch Notes auf Deutsch](docs/patchnotes-1.3.6.md)

* TheoScript records the size read from a concept with `plan` and `gauge`. Theo measures the finished geometry against it and names what is too small, too large, crowded or empty in the receipt. `--review` adds `scale.png`, `plan.png` and `eye.png` with 1.8 m figures and a metre scale. Exports do not change. [Plan the space first](docs/areas.md#plan-the-space-first)
* Added upright circles to the short syntax. `!12^ry30@z5` moves copies around an axis without turning them, for example the gondolas of a Ferris wheel. `!8^@x5` fills a circle around Z. Existing programs keep their meaning.
* TheoScript reads lengths in centimetres after `unit cm`. Expanded catalog blocks switch units themselves, so `--unpack` still prints a complete script.
* TheoScript positions may omit a height of 0. `put`, `row`, `trail` and `scatter` accept catalog prefabs and asset kinds without a definition, for example `put lamp 2,1`.
* TheoScript places figures from [Anima](docs/theoscript.md#figures-from-anima) with `actor`, `walk`, `cast`, `duel` and `anima`. Positions follow `unit cm`. A figure can also just walk or stand, without a cast.
* `--godot`, `--godot-only` and `--godot-stage` accept these figures. `world.tscn` then contains an `Actors` node that plays the scene by itself and hands each figure to the game. [Figures in Godot](docs/theoscript.md#figures-in-godot)
* Script receipts list [small modelling slips](docs/theoscript.md#hints) under `hints`: parts that hang in the air or narrowly miss their neighbour, ivy beside its wall and roots that cut through a stone. Reviews add the issue `model_hints`. A single object names its parts. Exported files do not change.
* `studio` and `light` in TheoScript accept `key=value` settings besides JSON. Existing scripts build identical files.
* Shorter README with its own TheoScript chapter. The longer examples moved to [the tour](docs/tour.md).

## 1.3.5

**Local extension for sharing models.** [Library guide](docs/library.md) · [Examples](examples/library)

- Collect completed TheoScript definitions with `library save` or `library split`. Split re-reads the pack and verifies the world and studio. Extend a collection with `--base`, select entries with `--only` and keep old snapshots.
- Load named `.thlib` packs with `--library`, search with `library list --find`, check them independently and merge with prefixes. Use `param`, `p.NAME` and `color.NAME` for variations. Each model keeps its own palette.
- Add `--brief` to a review or run `review DIR` on a previous review. Full reports and both images remain available. Batch jobs and the optional MCP adapter support the new workflow. Look for `check.library` and `check.brief` in `info --check`.
- Collections and `unit cm` work together. A stored model remembers its unit as `model NAME unit=cm`, so it keeps its size in every scene. Older builds reject such an entry instead of building it 100 times too large. Entries in metres are unchanged.
- A `use` name wins over a catalog name in `put` and `row`. `library save` and `library split` accept scenes with figures from Anima. The figure stays in the scene.

[Patch Notes auf Deutsch](docs/patchnotes-1.3.5.md) · [Agent workflow](AGENTS.md) · [Example source](examples/script/court.ths)

The previous public 1.3.0 binary cannot run `.ths` files. Build this checkout with `python tools/theo.py doctor -o calibration` or `cargo build --release --locked`. Check the selected binary with `info --check`. Expect `theo` to be `1.3.5` and both `check.script` and `check.areas` to be true. The world, recipe and asset formats keep their own version numbers.

The courtyard example takes 54 input tokens in shorthand and 6,791 in expanded TheoScript. It produces the same GLBs in both forms. [Measurement method and limits](docs/results.md#135). Change a single placement with `-i --godot-only --delta` to reuse unchanged models.

* Added [area recipes](docs/areas.md) for biomes, landmarks, settlements, rivers, vegetation and detail groups, with three quality levels, editable `--unpack` output and parallel model builds in mixed terrain scenes.
* Added the project-local `tools/theo.py` launcher, calibration scene, source identifiers, report comparison and bounded batches. `--review` checks two rendered views, optionally targeting a named model. `--godot-stage` adds inspection lighting, a camera and water shading to a separate Godot scene. The regular game export remains independent.
* Added [branching roots, shaped rock layers, river wakes, cascades and spray](docs/nature.md), reusable variant families, procedural wetness and wear, automatic static PBR maps, preview drafts and matching CPU/Vulkan lighting controls. Independent atlas builds can share the model worker pool. The scene limit is 128 prototypes.
* Added optional [lossless EXT_meshopt_compression](docs/meshopt.md) for GLBs and a checked converter. Plain GLBs remain the default for Godot and other readers.
* Added opt-in [local TheoScript tools](tools/mcp/README.md) with in-memory revisions, focused help and exports to an operator-selected directory.
* Added [TheoScript](docs/theoscript.md) for compact, deterministic areas, procedural geometry, checked world v1 expansion, live edits and a three-file Godot export. Try `theo spec script`.
* Added [local brush editing](docs/sculpt.md) with `theo sculpt`, eight repeatable brushes, masks, symmetry and optional smooth subdivision in JSON v1.
* Added bidirectional normal projection with named parts, embedded tangent-space textures and miss limits for game assets and world prototypes. CPU and Vulkan previews sample the exported frames and textures.
* Added optional [refracted sunlight](docs/water.md#trace-light-through-water-and-glass) on CPU and Vulkan. Try the [submerged compass](examples/looks/sun-compass.json) or add `caustics` to a beauty look. Existing looks keep their original light connections.

## 1.3.0

* Added [currents and sunlight](docs/water.md) to CPU and Vulkan rendering. Flow in metres per second drives waves and foam. A lit entry point and the distance inside a medium determine the in-scattered colour.
* Added stratified sampling, up to four paths from one primary hit, an optional aperture guide and a three-colour environment. Existing looks keep their previous sampling sequence.
* Added height-dependent mist, drifting illumination, spot patterns, roots, moss, foliage, fine grain and glTF sheen. The [watermill](examples/world/brook.json) demonstrates the new controls.
* Split large eligible scene libraries into bounded parallel batches while preserving mesh order, budgets and diagnostics. Added a flow test to `info --check` and extended the [look schema](docs/schema/look-v1.schema.json).
* The CLI reads older 1.x jobs. Older binaries reject new fields. Native look parameters stay with the source files. A GLB carries static geometry and supported material extensions.

## 1.2.0

* Added [native Vulkan rendering](docs/gpu.md) for all six PNG passes, shared mesh instances and `game`, `world` and `generate` previews. `--device gpu` requires hardware ray queries. `--device auto` reports a fallback. The default stays on the CPU.
* Added `info --devices`, a rendered mask comparison with `--check` and per-image device diagnostics. The default Cargo build includes GPU support. Use `--no-default-features` for CPU-only builds.
* Added thin-lens focus, rectangular area lights, a second GGX lobe for clearcoat, slope-dependent pigment, an optional film response and per-light highlight limits to both renderers. The [dusk lantern](examples/looks/tide-lantern-dusk.json) exercises these options.
* Styled glTF and game exports carry optional `KHR_materials_clearcoat` data. The JSON job versions remain unchanged. Older parsers reject new fields.
* Added a [paired token check](tools/measure/check_v12_tokens.py) that reimports the actual GLB files before reporting counts.

## 1.1.0

* Added [sweep, loft and lathe](docs/profiles.md) to model JSON v1, including preflight counts and ordinary topology checks. The compact language and v3 graph retain their existing formats.
* Added five procedural surface patterns, emission, dielectric paths with absorption and coloured shadows, soft local light sources, spotlights, distance limits, single scattering, contrast and optional bloom. The [tide lantern](examples/tide-lantern.json) is a complete example.
* Added glTF material extensions for transmission, volume, index of refraction and strong emitters. Native surface detail and atmospheric effects remain in the look file.
* Parallelised bounded world prototype builds. Reused an identical full layout for both snapshots while keeping the files independent. Preserved distinct culling and low-detail previews.
* Extended `info --check`, CLI help, editor schemas and integration checks. See the [local results](docs/results.md).

## 1.0.0

* Established the [1.x process contract](docs/cli.md) with stable command meanings, versioned job formats and status codes. `theo info` prints capabilities and limits. `theo info --check` exercises the installed executable entirely in memory.
* Added [editor schemas](docs/schema) for JSON models v1 and v3, material looks, recipes, scenes and agent jobs. Added isolated execution tests for the documentation and a second check of the shipped JSON examples.
* Hardened the recipe and scene readers. Objects with named fields are required where the format calls for objects. Positional arrays that were inadvertently accepted in those positions in 0.8 or 0.9 must be converted to objects. Vectors, node tuples and lists keep their documented array syntax. Large collections are checked during parsing.
* Verified the existing model, material, image, session, correction and MCP paths along with the new exports. See the [local release report](docs/ergebnisse-1.0.md) for measurements and platform coverage.

### Upgrading from 0.5

Rebuild with `cargo install --locked --path .`. If a previous executable is still on your PATH, check `theo --version` and run `theo info --check`. Existing compact, v3 and JSON v1/v3 model inputs still work. Keep using `--max-tris` for hard limits. Opt into reductions with `game --lod`. Give each directory export a fresh name. The separate MCP adapter still provides the scoped correction tools documented in [its guide](tools/mcp/README.md).

## 0.9.0

Added [scenes](docs/world.md) with prototypes, deterministic placement, terrain snapping, spatial chunks, shared GLB meshes, distance-selected views, CPU rendering of instances and optional Godot 4 MultiMesh export. Added scale tests up to 50,000 placements.

## 0.8.0

Added [editable recipes](docs/generate.md) for plants, rocks, tiled terrain and modular buildings. A seed reproduces the variation. The regular JSON model and its look can be edited independently. Terrain edges can be locked during simplification.

## 0.7.0

Added [surface tools](docs/surfaces.md). The exporter can shrink repeated textures or bake a base-colour atlas with UV charts, padding and tangent frames. It measures coverage, colour error and storage per level.

## 0.6.0

Added [asset export](docs/game.md) with bounded geometry simplification, part protection, reuse of identical meshes, four-view silhouette checks, per-part volume checks, simple collision boxes and optional Godot 4 scenes.

## 0.5.0

Added [local constrained corrections](skills/theo/references/agent.md), replayable checkpoints, measurement traces, evidence directories and optional MCP integration. The [earlier milestones](docs/roadmap.md) cover the solid kernel, compact language, v3 expressions and CPU rendering.
