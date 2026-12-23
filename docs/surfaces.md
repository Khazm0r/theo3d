# UVs and texture budgets

The game exporter keeps the source materials by default. Procedural tiles are baked once per asset invocation, compressed once per material and re-used across levels. Identical encoded images share a single texture within each GLB. Material names, metallic factors, roughness and assignment stay separate. Each GLB is self-contained.

## Choose a surface layout

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 -o cart-tiles
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --atlas 512 --padding 2 --lod 5000,2000 -o cart-atlas
theo game 's1 16 8@x2~x' --look examples/game/stone.json --atlas 256 --lod 320 -o stone
```

* For a smaller file with repeating artwork, use `--texture-size` with a power of two from 16 to 1024. The number caps both dimensions. Smaller tiles keep their original resolution. The box filter averages in linear colour space, then returns to sRGB. UV repeat and seed-dependent offsets are preserved.
* For paintable coordinates, use `--atlas` with a power of two from 32 to 2048. Each level gets its own UV layout and one embedded RGB base-colour texture. The adjacent `lodN-atlas.png` is a byte-for-byte copy for inspection or painting. An external edit to this copy does not change the embedded GLB. Identical mesh instances share UVs unless normal projection is enabled. Materials remain individually selectable, so one atlas does not imply a single draw call.
* These options are mutually exclusive. `--padding` with an atlas reserves 1 to 8 pixels around each island, default 2. Tiles are exported with mipmaps, an atlas without them. Increase the padding before you turn them on, or use the original tiles at long range. The atlas is a new sampling of the original appearance. `--preview` renders the input material on that level’s geometry by default. With `--bake-normals`, beauty previews read both packed textures. Check the actual GLB when judging the effect of resampling.

## Reading the checks

`levels[i].textures` describes source and exported texel counts. `color_rmse` is normalized RMS error on sRGB bytes in [0,1]. For resized tiles the sample set is all original pixel centers of the changed tiles. For an atlas it is four barycentric samples per stored triangle, weighted by 3D area. Small details can still have large errors. Inspect the peak channel error and subpixel triangles. `--max-color-error` defaults to 0.1 and `--min-uv-area` optionally enforces a minimum triangle area in square pixels. Missing a threshold returns 4. `--best` keeps the result for inspection. Too little space, a degenerate UV or an overlap fails before publication even with `--best`.

The atlas builder cuts along source seams, part boundaries and changes of oriented dominant projection. It tests chart intersections, falls back to separate islands for a folded projection, then packs rectangles in height order. Each rectangle has its own edge dilation. Tangents use the chart axes and corner normals with the glTF handedness sign. The [glTF vertex attributes](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#meshes) use the same axis rotation as the geometry. The implementation uses planar charts. Highly curved surfaces may stretch or fragment. With [normal baking](sculpt.md), the target alone needs a UV layout. Each GLB receives a second, linear RGB image as its normal texture. Its copy on disk is `lodN-normal.png`.

Up to 262,144 input triangles can use the atlas path. Pair testing is bounded at eight million visits per pass. Baking is bounded at 128 million pixel candidates. Repeated UVs of instanced geometry count once. `uv_area` is the triangle coverage of a unit square and `reserved_area` includes bounding rectangles and padding. Final overlap and non-degeneracy tests use the exact binary32 UVs written to the file.

## Independent verification

```sh
python tools/validate/attributes.py cart-atlas stone
python tools/measure/check_surfaces.py target/release/theo -o surfaces --node node --blender blender --godot godot
```

The first command reads the actual index and attribute buffers. The optional second command runs ten assets, a Khronos validator installed under `tools/validate`, re-imports all cart variants into Blender and checks a running Godot scene. Each external executable is optional. The Blender check samples every imported triangle centroid, including repeated parts. Its sample set differs from the internal one.

## Patterns and traces of use

One word gives a material its structure, a second one its age. The renderer and Godot compute both from the position on the model, so there is no texture, no repetition and nothing to bake.

```text
mat Oak 7a5030 detail=wood age=.5
mat Wall d9ccb4 detail=plaster cracks=.4 streaks=.6
```

![Twelve patterns on a wall, a box and a sphere, far and near, native and in Godot](1.4.0/surfaces.png)

From left to right: far native, far Godot, near native, near Godot, then the next pattern. In reading order wood, planks, tiles, blocks, hewn, plaster, marble, granite, concrete, metal, weave, plain. The near pictures have `age=.4`. The lights of both renderers differ, the surfaces do not.

| Material | Recommended line | What it draws |
| --- | --- | --- |
| Wood, planed or carved | `mat Oak 8a5a34 detail=wood` | Growth rings, knots, pores and end grain. Runs along the longest side of each body |
| Floor boards, cladding | `mat Floor 8f6a44 detail=planks` | Boards 14 cm wide with joints and nails, each from another tree. `frequency` is boards per metre |
| Glazed or cement tiles | `mat Tile 2f7f92 detail=tiles` | Tiles 33 cm wide, each with its own tone and tilt. `tint` colours the joint |
| Masonry | `mat Wall a89a84 detail=blocks` | Rough blocks 71 by 36 cm in shifted courses |
| Cut stone, rubble, pillars | `mat Stone 8d8577 detail=hewn` | Chisel marks and pits. Every body is its own piece |
| Plaster, clay, limewash | `mat Wall d9ceb8 detail=plaster` | Trowel marks, clouds and stains |
| Marble | `mat Column e6e1d6 detail=marble` | Thick and thin veins through the whole body |
| Granite, terrazzo | `mat Slab 9a9290 detail=granite` | Coarse crystals in three tones |
| Concrete, cast stone | `mat Beton 9c9b96 detail=concrete` | Clouds and air holes |
| Metal | `mat Iron a9adb0 detail=metal` | Brushed along the longest side, fine scratches. Sets `metal=.9 rough=.4` |
| Cloth, carpet | `mat Rug 8c2f33 detail=weave` | Warp and weft, 160 threads per metre. `tint` colours the weft |
| Paint, plastic, panels, bone | `mat Panel d8d8d4 detail=plain` | Hardly visible unevenness, the default below `age` |

Each pattern brings its own `frequency`, `bump`, `contrast`, `variation`, `rough` and `metal`. Name one of them only to change it. `tint=RRGGBB` sets the second colour, `seed=N` another piece, `grain=0..1` more micro relief. `axis=x|y|z` fixes the direction of wood and metal. For all patterns except planks, tiles, blocks and weave a smaller `frequency` means larger features. The older patterns [stone, bark, oxide, moss and others](profiles.md#material-layers) keep their look. They lie in the world, the new ones on the model and move with it.

`age=0..1` adds everything that suits the material. Single words set or change one trace, all from 0 to 1, on any pattern.

| Word | Effect | Needs |
| --- | --- | --- |
| `edges` | Light, rubbed edges, polished on metal | Sharp edges of the body |
| `dirt` | Dark grime in joints, inner corners and near the floor | Floor at Z = 0 of the model |
| `streaks` | Water marks running down from the top of a body | Upright faces |
| `rust` | Rust from corners, the floor and in spots. Takes the shine off metal | Best on `metal` |
| `dust` | Pale dust on faces that look up | |
| `cracks` | Branching cracks with depth | Best on mineral materials |

* All of it works without baking. `bake=auto` paints the same picture into the atlas.
* A body is one connected shape. Two shapes that merely touch do not know each other, so there is no dirt in the corner between them, except near the floor. A streak starts at the top of its own body, not below the shelf above it.
* A model that hangs or stands on another one has its floor at its own Z = 0. Set `dirt=0` there if that is wrong.
* `edges` needs real edges. Use a material with `smooth` below the angle of the edge, a rounded shape shows none.

Starting points for the materials of the eleven [hall styles](areas.md#large-spaces-in-one-line). Keep the colours. Leave out `frequency`, `contrast`, `bump` and `rough` of the old line unless named here.

Where a style already models single boards, stones or tiles, use `wood`, `hewn` or `marble`, which give every piece its own tone. `planks`, `blocks` and `tiles` draw the joints on a plain wall.

| Style | Patterns |
| --- | --- |
| `stone` | Wall `hewn frequency=1.5`, floor `marble`, trim `hewn bump=.35` |
| `castle` | Wall and stone `hewn age=.5`, floor `hewn bump=.4 dirt=.5`, trim `hewn bump=.4 edges=.4`, beams and planks `wood age=.3`, iron `metal rust=.3`, cloth `weave` |
| `desert` | Wall `plaster age=.35`, tile and blue `tiles frequency=5`, floor `marble contrast=.3`, brass `metal edges=.4` |
| `dwarven` (built in) | Wall and stone `hewn edges=.4 dirt=.3 streaks=.3`, trim the same with `bump=.3`, floor `granite rough=.35`, bronze `metal metal=.75 age=.35`, iron `metal metal=.35 rough=.6 rust=.3` |
| `elven` | Wall and trim `marble contrast=.25`, floor `marble`, gold `metal bump=.2`, outside `plaster age=.2`, tile `hewn edges=.2` |
| `industrial` | Concrete `concrete age=.6`, floor `concrete frequency=4 dirt=.5 rough=.46`, steel, frame and pipe `metal age=.5 metal=.3`, paint `plain edges=.7 rust=.3`. Built in |
| `nordic` | Wall, post and carve `wood age=.3`, stone `hewn dirt=.4`, iron `metal rust=.3`, shingle `wood edges=.3`, turf `moss` |
| `station` | Panel, shade and accent `plain edges=.3 dirt=.2`, floor `plain edges=.4`, metal `metal bump=.2 metal=.4`. Built in |
| `temple` | Wall, trim and column `marble contrast=.3`, floor and inlay `marble`, gold `metal bump=.2` |
| `timber` | Post, beams, walls, boards and floor `wood age=.3`, stone `hewn dirt=.4`, iron `metal rust=.3`, plaster `plaster age=.3`, shingle `wood edges=.3` |
| `underworld` (built in) | Wall and stone `hewn cracks=.4 edges=.3 dirt=.3`, floor `hewn rough=.3 bump=.35 cracks=.4`, bone `hewn contrast=.4 bump=.3 cracks=.4 dirt=.5`, iron `metal metal=.5 rust=.5` |

### In Godot

Metal mirrors its surroundings. Without a sky or a `ReflectionProbe` `metal=.9` turns almost black there, `metal=.3` to `.45` still reads as metal.

`world.gd` shows these materials with one shared shader in `world.tscn`. It works in Forward+, Mobile and Compatibility. The final pattern is there in the first frame. Details fade before they become smaller than a pixel, so nothing shimmers in the distance. Closer than 2.5 m the relief gets gentler, or a lamp beside a wall would fill it with black holes. Copies may move, turn and be scaled, the pattern stays on them.

* `materials` on the world node replaces materials by name, for example `{"Oak": preload("res://oak.tres")}`.
* `surfaces = false` keeps plain `StandardMaterial3D` materials.
* A material that has its own textures in `library.glb` is left alone. Baked models are never touched.
* The materials are `ShaderMaterial`s with the same names. Change one at run time with `set_shader_parameter("albedo", color)`.
* The shader costs more than a plain colour. In a hall of 12 by 20 m at 1920x1080 on an RTX 4080 SUPER it added 0.1 to 0.2 ms per frame in Forward+, 0.3 ms in Mobile and 0.3 to 0.7 ms in Compatibility. Bake the models or switch `surfaces` off for weak phones. The very first start on a computer compiles the shader once, about half a second longer than before.
* `library.glb` carries the distances to edges and the top in further UV channels, only for materials that need them.
