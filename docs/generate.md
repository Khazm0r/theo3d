# Seeded models

A generator is a short way to write a regular Theo model. Its outputs are plain, editable JSON. No extra software or online account is involved.

| Timber house | Autumn crown | Alpine fir |
| --- | --- | --- |
| [![House and slate roof](atelier/house.png)](../examples/generate/house.json) | [![Autumn broadleaf](atelier/maple.png)](../examples/generate/maple.json) | [![Snowy pine](atelier/snow.png)](../examples/generate/snow.json) |

```sh
theo generate examples/generate/house.json -o house --preview
theo -f house/model.json --look house/look.json -o cottage.glb
theo game --recipe examples/generate/pine.json --lod 800,480 --distances 12,30 --godot -o fir
theo game --recipe examples/generate/terrain.json --lod 1000,600 --godot -o hillside
```

`generate JOB` without an output directory prints the validated v1 document. `generate -` takes a UTF-8 job from stdin. With `-o NEW_DIR`, it writes `model.json`, `look.json`, the expanded `recipe.json` and `generated.json` with bounds, part counts and feature data. `--preview` adds a PNG. Edit dimensions, transforms, vertices and material selectors in the ordinary files. The game command accepts the same recipe directly, retains these four files and runs the normal validation, simplification and export steps. `--look FILE` can override the generated look.

## Input

```json
{"v":1,"seed":42,"make":{"pine":{"height":5,"tiers":5,"snow":true}}}
```

Use one generator and an unsigned integer seed from 0 to 4,294,967,295. Coordinates are metres, Z up. Exact reproducibility applies to a fixed version and build. A seed changes details within a family. Structural modules keep their connection surfaces and can vary only in material appearance. Parts can overlap, as in ordinary Theo assemblies.

| Generator | Required fields | Optional fields |
| --- | --- | --- |
| [pine](../examples/generate/pine.json) | `height` 0.3–60, `tiers` 3–9 | `snow`, default false |
| [oak](../examples/generate/oak.json) | `height` 0.3–45, `branches` 3–14 | `autumn`, default false |
| [grass](../examples/generate/grass.json) | `height` 0.04–3, `blades` 3–96 | `flowers`, default false |
| [rock](../examples/generate/rock.json) | nominal `size` 0.05–80 | `moss`, default false |
| [terrain](../examples/generate/terrain.json) | `tile` integer pair in ±2,048, `cells` 2–128, `size` 0.5–256, `relief` 0 to size, `base` 0.01–100 | `plaza` radius in 0–4,096, default 0 |
| [building](../examples/generate/gate.json) | `module`, `span` 1–30, `height` from 0.42 to 1.4 times the span and `thickness` from 0.04 to 0.22 times the span | none |
| [plant](../examples/generate/willow.json) | `kind`, a name of [the plants](areas.md#plants-and-fields), `height` from 0.3 to 3 times the usual one | `season` summer, autumn or winter, `detail` 0.2–1, `form`, `color` |

A plant brings two simpler models for the distance and takes no `--lod`. Its leaves are separate closed bodies in one part, written as a mesh with `"swarm":true`. Such a mesh may cross itself between bodies. It can be moved, turned and scaled, but not used in boolean operations. The recipe `furrows` belongs to the `field` line of TheoScript.

Counts must be integers. Each recipe is limited to 256 named solids and the normal source and model budgets. The tree species use a trunk, separate branches or whorls and irregular clusters. The autumn example uses the oak generator with autumn colours. Blades have actual thickness. A rock's nominal size controls the base stone. Moss can extend beyond it.

## Terrain

A tile spans `[i × size, (i+1) × size]` in X and the corresponding interval for j in Y. Keep seed, grid resolution, size, relief, base and plaza identical across neighbours. The top is triangulated on a common integer grid. Left and right edges are listed in increasing Y, top and bottom in increasing X. The undersurface is closed at `−base − relief/2`. A positive plaza radius flattens the area around the global origin, with a smooth transition. Independent tiles have their own vertical side walls. For a single seamless surface use matching grid parameters and place the exported tiles at the same origin. Duplicate side walls can be removed in a downstream terrain-only renderer.

The recipe route automatically locks the outer grid and keeps remaining top faces consistently oriented. For a hand-edited document use `--border ground` to protect the edge. A generated terrain with colliders enabled exports `heightmap.json` and, with `--godot`, a full-detail [HeightMapShape3D](https://docs.godotengine.org/en/stable/classes/class_heightmapshape3d.html) on the upper surface. The grid rows run in increasing Godot Z. Physics remains at full resolution while visual triangles change. The underside and vertical skirts are visual. A free-standing model document no longer carries the recipe's grid metadata.

## Modular architecture

Wall, window and gate sections have matching end planes. Their axes point along X, with a facade facing −Y. A corner turns west to north. A tower has four connectors. Align two socket positions with opposite normals and equal section dimensions. For a straight row of four-metre modules place their origins at X = 0, 4 and 8. The `features.sockets` entries store local connection positions, outward normals and cross sections. Trim is allowed to protrude away from end planes. The gate's `features.opening` reports a clear rectangle at floor height. The recipe exporter requires at least three boxes to keep it clear or accepts `--colliders 0`.

`roof` has a base anchor at the roof bearing plane, with projecting eaves. `house` adds a doorway, windows, chimney and roof. The house is a solid exterior prop. Its entrance marker supports placement. It has no traversable interior. The detailed building uses many independent rectangular parts. A budget below the minimum needed to preserve them returns 4. Use a simple module or a shorter design where a lower polygon count matters.

## Reproduction

```sh
python tools/measure/check_generators.py target/release/theo -o checks --godot godot --node node
python tools/measure/check_tiles.py target/release/theo
```

The optional importer and validator arguments enable external checks. The tile test reads the final binary positions, including all levels of 64 tiles. The pictures above were rendered from the generated look at 448 × 448, with 96 samples.
