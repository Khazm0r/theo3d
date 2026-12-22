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
