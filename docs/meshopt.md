# Lossless GLB transport in Theo3D 1.3.5

A regular GLB remains the default. Use `--meshopt` for a reader that supports [EXT_meshopt_compression](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Vendor/EXT_meshopt_compression/README.md). Check `theo info --check` for `check.meshopt`.

## Build or convert

```sh
theo 'b2;c.5 4;-' -o part.glb
theo meshopt part.glb -o part.small.glb
theo meshopt part.small.glb --decode -o part.restored.glb
theo 'b2;c.5 4;-' -o direct.glb --meshopt
theo game -f examples/handwagen.theo --lod 5000 -o cart01 --meshopt
theo script examples/script/brook.ths -o crossing01 --meshopt
theo world examples/world/hamlet.json -o hamlet01 --meshopt
```

The converter checks the complete round trip before publishing a packed file and verifies the stored CRC32 on restore. Expect `ok`, `verified`, `input_bytes` and `output_bytes`. Use fresh filenames. It accepts canonical single-buffer Theo GLBs with contiguous views and a maximum file size of 256 MiB. `--decode` expects Theo's own packed layout. Other tools may rewrite metadata and need their own decoders.

* On a single model the flag applies to a `.glb` destination, including a styled scene. On `game` it applies to the LODs and any collision GLB. On `world` and `script` it covers the full, view and library GLBs.
* The extension is required in a packed file. There is no uncompressed geometry copy inside it. A reader without support needs the plain GLB. For Godot run `theo script examples/script/brook.ths -o game01 --godot-only`. Keep `library.glb`, `world.tscn` and `world.gd` together. The game and scene commands reject `--meshopt` with a Godot preset.
* The [Rust codec](https://docs.rs/meshopt-rs/0.1.2/meshopt_rs/) uses the v0 vertex bitstream for unfiltered attribute bytes and v1 index sequences (`INDICES`). This preserves the order of every corner, including the first index of each triangle. Positions, UVs, normals and tangents stay at their supplied precision. Material parameters, node transforms, instances and embedded PNG bytes are retained.
* A smaller file is workload-dependent. Textures stay PNG, small views have overhead and a tiny GLB can grow. This switch changes file transport. It does not reduce the triangle count, the decoded vertex data or the amount of source text a model writes. Measure import and rendering separately.
* A validator which reports `UNSUPPORTED_EXTENSION` cannot validate the compressed bitstream. Check restoration byte by byte, validate both GLBs, and test the packed file with a second decoder or the intended importer.
