# Sculpt a relief and bake it for a game

Sculpting moves vertices. Use it to change a root's outline, build a knuckle or cut a groove into a stone. A normal map carries the direction of that detailed surface onto a simpler mesh. The fine marks react to moving lights. The target mesh still determines the outline, collisions and cast shadows.

## Try a finished example

Run from the repository root with a local Theo 1.3.5 build that reports `check.normal_bake` and `check.sculpt` in `theo info --check`. The [base](../examples/sculpt/fern.json), [79 strokes](../examples/sculpt/fern-high.json) and [studio lighting](../examples/sculpt/fern-look.json) are editable text files. Start with a new output directory.

```sh
theo sculpt -f examples/sculpt/fern-high.json -o fern.html
theo -f examples/sculpt/fern-high.json --look examples/sculpt/fern-look.json --device auto -o high.png
theo game -f examples/sculpt/fern.json --high examples/sculpt/fern-high.json --look examples/sculpt/fern-look.json --atlas 1024 --padding 4 --bake-normals --cage 0.13 --max-miss 0 --lod 640,320 --distances 4,10 --godot --preview --device auto -o fern-game
```

Open `fern.html` in a browser to edit the strokes. Compare `high.png` (81,920 triangles) with `fern-game/lod0.png` (1,280 triangles). The same lamp illuminates both. Import `lod0.glb` by itself or keep the entire directory for `asset.tscn`. The other meshes use 640 and 320 triangles. The 64× ratio compares triangle counts only. There are extra texture bytes and UV seams.

For independent verification, open the GLB in a viewer, rotate the light and check the response from several angles. Blender can import the GLB and render it with Cycles. Theo's own CPU and Vulkan renderers, brush evaluation and normal baking work without Blender.

## Make your own

1. Run `theo sculpt -o studio.html` to start with a rounded stone, or pass `-f model.json --part Bark` for one named part. Open the HTML locally. It contains the mesh, brush tools and editable input. It needs no server. Treat the HTML as a copy of the input model.
2. Drag on the surface. Orbit with the right mouse button or Alt, pan with the middle button, and zoom with the wheel. The touch interface has separate sculpt and orbit modes. Use Shift to smooth, Ctrl to invert a signed brush, Ctrl+Z to undo and Ctrl+Y to redo. Use **Vorher** to inspect the refined mesh before the strokes.
3. Save **Basis speichern** and **Skulptur speichern** before closing. These are separate JSON downloads. Browser changes are temporary. Keep the original open until the native geometry check succeeds. A strong stroke can push one side through the other. Undo it and reduce strength if Theo rejects the result.
4. From the download directory, run the following for the default part `Stone`. If your browser adds a number to a filename, use the actual filename.

```sh
theo -f Stone-hoch.json -s
theo sculpt -f Stone-hoch.json -o next.html
theo game -f Stone-basis.json --atlas 1024 --bake-normals --high Stone-hoch.json --preview --godot -o stone
```

For large silhouette changes, first establish the new shape on the target. For example, give the whole root its bend and separate its branches before sculpting the bark. Use a high copy of the same model for the smaller cracks. Keep both versions aligned. A map cannot add branches or fill holes.

## Script a brush

A JSON v1 part accepts an optional `sculpt` object. The following recipe gives the top of a metre-wide tile a curved ridge. Save it as `ridge.json`.

```json
{
  "v": 1,
  "parts": [{
    "id": "Tile",
    "shape": {"box": [1, 1, 1]},
    "sculpt": {
      "subdivide": 5,
      "strokes": [{
        "brush": "draw",
        "path": [[-0.32, -0.1, 0.5], [0, 0.12, 0.5], [0.32, -0.1, 0.5]],
        "radius": 0.12,
        "normal": [0, 0, 1],
        "strength": 0.45
      }]
    }
  }]
}
```

```sh
theo game Tile:b --atlas 512 --bake-normals --high ridge.json --cage 0.07 --max-miss 0 --preview -o tile
```

| Brush | Positive strength | Negative strength |
| --- | --- | --- |
| `draw` | Raise along the supplied `normal` | Engrave |
| `inflate` | Raise along each vertex normal | Deflate |
| `grab` | Move by a fraction of `delta` in metres | Reverse `delta` instead |
| `smooth` | Approach the neighbour average | Unsupported |
| `flatten` | Approach the local plane through the nearest point of the path | Unsupported |
| `pinch` | Pull the surface towards the stroke | Spread |
| `crease` | Pinch and cut a narrow groove | Pinch and raise a ridge |
| `mask` | Protect vertices from subsequent strokes | Remove protection |

* Every stroke uses a polyline of 1–256 XYZ points, a positive radius in metres and nonzero strength in [−1, 1]. Each affected vertex takes the nearest point along a stroke once. Repeating an entire stroke builds up material. Repeated points within a stroke do not.
* `draw` and `flatten` require a nonzero `normal`. It also limits the brush to front-facing vertex normals. This directional check does not test occlusion. Only `grab` takes a nonzero `delta`. Mask weights accumulate and clamp to [0, 1].
* Choose `falloff` from `smooth` (default), `linear` and `sharp`. Optional `mirror` is `x`, `y` or `z`. Each axis reflects about its zero plane. Points on the plane stay on it. Overlapping copies act once per vertex.
* Theo applies the stack after the part's edge edits and transforms, before any Boolean. Coordinates are in the placed model's frame. `subdivide` takes 0–8 steps, each splitting a triangle into four with shared midpoints. `relax` blends straight splits (0) with smooth subdivision (1). Smoothing can shrink the mesh. Use zero for hard edges.
* Each stack must do something. Supply at least one subdivision or one stroke. A part holds up to 256 strokes. The whole job allows one million triangles and 128 million work units. For each stroke, multiply the refined face count by one plus the path length, doubling only the path length when mirrored. A stroke reaching no eligible vertex reports `sculpt_miss` with its zero-based index.
* The editor caps the selected mesh at 131,072 triangles. It reuses prior settings or chooses enough subdivision to reach at least 5,000 faces. Override with `--subdivide` and `--relax`. A regular v1 assembly keeps other parts and their edits. For compact programs, graphs and Boolean results the editor snapshots all evaluated solids as raw v1 meshes. That snapshot must also fit the editor limit and 8 MiB document budget. Edit signed cavities through the original operands. Keep the source program for future parameter changes. `--plan` cannot encode a brush stack.

## Projection and quality checks

* `--bake-normals` requires `--atlas`. A separate `--high` accepts a model file. Alternatively the original full-resolution input supplies detail to every level including itself. The latter is useful for procedural bump or reduced levels. Only the target needs UVs. Very detailed high meshes can be used as sources even when they are too complex to unwrap.
* Match all part IDs exactly. Order may differ. Theo casts in both directions along the target shading normal and keeps the nearest compatible, equally oriented hit of the same part. `--cage` sets the search distance in metres each way, defaulting to 10% of each source part's bounding-box diagonal. Parts in a baked asset get independent UVs even when their shapes match. World placements still share the finished prototype.
* Source normals use the target look's smoothing angle and procedural bump at `look.time`. Normals are stored as a static linear RGB8 texture using [glTF tangent frames](https://github.com/KhronosGroup/glTF/blob/main/specification/2.0/Specification.adoc#meshes) with +Y green. Lighting and shadows remain dynamic. `--pass normal` produces a camera image in world space, unsuitable as a material texture.
* `lodN-normal.png` is an exact copy of the embedded `normalTexture`. Editing the sidecar does not edit the GLB. The game and world beauty previews read the packed UVs and both images on CPU or Vulkan. Theo can also shade procedural tint, roughness, flow and optical effects that may differ in an engine. The brush editor uses a separate clay view.
* Read `levels[i].normal_map` in `asset.json`. It records the source triangle count, map size, time, distances and the numbers tested, hit and missed. Counted samples include clamped island edges and exclude copied padding. Unmatched samples use neutral (128, 128, 255). Exceeding the default miss fraction of 0.02 returns 4. Set `--max-miss 0` for a strict check. Only `game --best` retains a valid export above the threshold for diagnosis. Inspect the part names and alignment before increasing the cage. A zero miss rate alone cannot guarantee an accurate silhouette or a match in deep undercuts.
* In a world prototype, combine `"atlas": 512` with `"bake_normals": {}` or set optional `high` (inline v1 or v3 model), `cage` and `max_miss` inside that object. The library stores both textures and reuses them across placements. The world manifest reports each level separately.
