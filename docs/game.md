# Game assets

`theo game` builds a complete GLB and up to seven cheaper variants. Each part keeps its own name, material binding, genus and six bounding planes. All files are local. Only the optional import and comparison tools need external software.

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --lod 5000,2000 --distances 8,25 --colliders 4 --resolution 512 --godot --stats -o cart
theo game 'rim:p1 .9 .2 64' --lod 160 --resolution 256 --colliders 0 -o rim
theo game 'a:s1 16 8;b:s1 16 8@x4' --keep a --lod 320 -o pair
```

Use [normal baking](sculpt.md) to carry high-resolution relief into every level. Combine `--atlas 1024 --bake-normals` with optional `--high detail.json`. Check `levels[i].normal_map` and `limits.max_miss` before using the GLB. The beauty preview samples the embedded maps. Baked parts within an asset get separate UVs so translated copies can have different high-resolution details. The collision mesh continues to follow the target geometry.

Choose a **new directory** in an existing parent. An existing file or folder is an error. Theo completes the export in a temporary directory beside the destination and renames it once. It accepts compact programs, versioned models, files and stdin like the main command. A regular `theo ... --max-tris N` still refuses an over-budget construction before export.

## Output contract

* `asset.json` and stdout have `v:1` and `kind:"asset"`. The ordered `levels` list starts at `lod0.glb` with the complete original. A level reports its cap, actual triangles, distance, file bytes, materials, node-to-mesh bindings, geometry buffer sizes, texture sizes, volume deltas, and per-view silhouette loss. Optional `--stats` adds microseconds to stdout only. `--preview` renders each source level as a PNG. A look with automatic framing can reframe the previews. The four checks use the same fixed cameras at every level.
* `--lod` takes strictly decreasing, positive caps below the original count. For a closed triangulated shell the count is even. A normal contraction removes two faces. A complete grid column may be refit as a group. `unused_vertices_removed` counts the net decrease in solid vertices before attribute splits. A part with at most 12 triangles is kept. `--keep id1,id2` locks entire parts. `--border tile` protects vertices on the four vertical planes of an XY tile.
* Checks use 192 pixels per side by default, configurable from 64 through 512. The loss is the number of pixels with changed foreground status divided by the union of foreground pixels. Empty views contribute zero and report zero union. `changed_id_pixels` also counts visible swaps between parts. Thresholds default to `--max-loss 0.08` per view and `--max-volume 0.06` per shell. Both are fractions. A small or occluded feature can disappear within those limits. Protect critical pieces explicitly.
* Exit 0 means every requested level passed. Exit 4 reports missed caps or silhouettes with `ok:false`. Only `--best` persists such a bundle, and exit 4 remains. Exit 2 indicates invalid data, exit 3 an I/O failure. No switch authorizes invalid topology. An infeasible request for 100 triangles cannot erase 106 independent parts.
* The exporter only reuses a stored mesh for the same oriented topology, material and corner attributes, with matching binary32 positions under the translation. A one-millionth tolerance handles normal roundoff. Node counts describe logical parts. Geometry bytes are buffer payloads, excluding render-engine allocations. Multiple GLBs duplicate their textures.

## Godot 4

Copy the whole directory into a Godot project and wait for GLB import. Place `asset.tscn` in your scene. It references sibling files, includes no studio lights or cameras and uses `lod.gd`. The active camera's distance to the transformed center selects the last reached threshold. The example uses level 0 below 8 m, level 1 up to 25 m and level 2 from 25 m. Omitted thresholds start at four times the model diagonal and double for each switch. Disable `automatic` for manual calls to `select_distance(metres)`. All levels stay loaded and switches are discrete.

`--colliders N` requests at most N boxes, from 0 to 256, default 4. `collision.glb` lets you inspect the approximation. The Godot file uses actual BoxShape3D resources on a StaticBody3D. A greedy merge covers every part bound. Empty space and holes can become solid. Select zero and design dedicated collision geometry for doors, terrain, moving parts or tight contact. For a moving object choose a suitable body type in the engine. Theo coordinates are metres, Z up. GLB and Godot use (X, Z, −Y).

## Algorithm and checks

The geometric priority uses [quadric error metrics](https://graphics.stanford.edu/courses/cs348a-01-winter/Papers/garland-heckbert.pdf) on endpoints, area weighting and a penalty for long edges. Part priorities depend on visible contours from four views. A local link check, normal checks and protected extrema restrict proposals. A regular closed sweep needs matching rings and connectivity for column refitting. Small bounded vertex updates can recover lost volume. Every candidate must pass the full solid validator, then binary32 tests. A rejected candidate reduces the available prefix for its part. The allocator tries to spend the remaining budget elsewhere. This bounded search can miss a feasible configuration. Cavity placement and signed volume are also checked for grouped results.

```sh
node tools/validate/assets.cjs cart
python tools/engine/check.py godot cart
python tools/measure/compare_lod.py target/release/theo --resolution 512 -o compare
python tools/measure/startup.py target/release/theo
```

The Node tool uses `npm ci --prefix tools/validate --ignore-scripts`. The Godot and Blender probes take a local executable. Run them on trusted generated directories. The Godot probe uses a temporary project and exercises actual import, shape dimensions, threshold boundaries and a moving camera. See the [scene file format](https://docs.godotengine.org/en/stable/engine_details/file_formats/tscn.html) and the [glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html).
