# Theo3D measurements

## 1.3.5

For the local library edition see [token counts and reproduction steps](library.md#messwerte). The measurements below describe the earlier public source. The local reference in `1.3.5/doctor.json` matches the library edition.

[Patch notes in German](patchnotes-1.3.5.md) · [Raw counts, file sizes and checksums](../benchmarks/v135-pc/theoscript.json)

The same 1.3.5 executable built each area from its checked-in shorthand and again from the output of `script FILE --unpack`. Each pair produced byte-identical `world.glb`, `view.glb`, `library.glb`, `placements.bin` and `studio.json` on the test PC. The newly generated sources contain the same scene expressed in different forms. Their file sizes naturally differ.

| Example | Expanded tokens | Input tokens | Reduction | Models | Placements |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Courtyard](../examples/script/court.ths) | 6,791 | 54 | 99.20% | 44 | 887 |
| [Mountain pass](../examples/script/pass.ths) | 4,543 | 334 | 92.65% | 30 | 670 |
| [Calibration](../examples/script/study.ths) | 2,138 | 207 | 90.32% | 9 | 29 |

These are source-text counts with `tiktoken-rs` 0.12.1, `o200k_base`, ordinary encoding, UTF-8, LF and a final newline. For the seven lines of the courtyard the counts including each newline are 9, 7, 9, 9, 9, 6 and 5. Compare the [short source](../examples/script/court.ths) with the [185 expanded lines](1.3.5/glockenhof-ausgeschrieben.ths). The compiler provides the area templates. A new motif can require substantially more input. No conversation, images, tool responses, authoring time or other tokenizer are included.

To reproduce the token comparison, build `tools/measure/Cargo.toml` in release mode with its lockfile. Pass the original file and its unpacked form as a JSON array of strings to `theo-measure count-batch` on stdin. Build both files into separate empty directories with the same executable and compare the five outputs above. The ordinary CLI and project launcher do not require the measurement tool.

In a separate export of the courtyard using `--meshopt`, the world GLB went from 41,035,716 to 32,699,880 bytes, a 20.31% reduction. Decoding the world, view and library GLBs restored their exact original bytes. Use the normal uncompressed three-file exports for Godot. Tested on Windows x64, Rust 1.100.1, native source ID `3ebfa8afebbd3462`. The image in the patch notes is a [native Vulkan render](1.3.5/glockenhof.png), 1,280 × 720, 32 samples.

## 1.3.0 on Windows x64

The [watermill](atelier/brook.png) used 21 shared meshes and 1,599 placements. At 12 samples per pixel the stratified sampler reduced variation across six seeds by **26.6%**. At 32 samples the reduction was **17.9%**. Both methods used the same camera samples, three bounces, two indirect paths and no denoising. The metric is the square root of the mean sample variance over all sRGB channels. RMS error against an average of two 256-sample renders also fell, from 10.822 to 8.145 at 12 samples and from 6.202 to 5.187 at 32. The reference itself has sampling noise. [Seeds and raw values](../benchmarks/v13-pc/noise.json) · [Experiment](../tools/measure/check_v13_noise.py)

At 960 × 540 and 16 samples, the [mean absolute channel difference](../benchmarks/v13-pc/watermill.json) from a Ryzen 9 7950X CPU render was 0.221 on a GeForce RTX 4080 SUPER and 0.232 on the integrated Radeon, on an 8-bit scale. Peak differences were 42 and 37. Blender 5.3.0 and a local Godot 4.8 build imported all 912,580 placed triangles. Blender imported the sheen on all 14 material entries that requested it.

The [25 fixed modelling tasks](../benchmarks/v13-pc/tokens.json) still used 498 program tokens in Theo versus 1,663 for Blender Python with `o200k_base`. The shared task, JSON source field and common reply brought the totals to 1,522 and 2,765. All 25 output pairs passed the geometry checks. These are counts of text for scripted jobs. They exclude tool discovery, model calls, failed attempts, images and billing.

[Local checks](../benchmarks/v13-pc/release.json) passed with Rust 1.100.1 and 1.85.0, with 320 tests per profile and three hardware tests run separately on each GPU. The CPU-only profiles passed 319 tests each. The [compatibility run](../benchmarks/v13-pc/migration.json) compared 684 requests and 32 styled exports against 1.2. There were no validator errors or warnings across 305 checks, including repeated exports. Linux and macOS were not tested locally. [Full report in German](ergebnisse-1.3.md) · [Test instructions](../CONTRIBUTING.md)

## 1.2.0 on Windows x64

The [native Vulkan renderer](gpu.md) took **0.491 s** for the [dusk lantern](atelier/tide-lantern-dusk.png) at 528 × 640 and **1.223 s** for the village at 1152 × 648, both at 16 samples per pixel. The CPU took 4.081 s and 10.749 s. A tiny 96 × 96 cube at four samples finished faster on the CPU, 17 ms versus 368 ms. Each result is the median of five fresh processes after one warm-up, including file output. Hardware was a Ryzen 9 7950X with up to 28 workers and a GeForce RTX 4080 SUPER. The mean RGB channel difference for the lantern was 0.062 on an 8-bit scale, with individual differences up to 106. [Times and pixel comparisons](../benchmarks/v12-pc/render.json)

With both programs already running, 25 fixed modelling tasks through GLB export took **122.44 ms** in Theo and **401.01 ms** in Blender 5.3.0. The 106-part wagon accounts for much of the difference. Excluding it gives 114.06 ms and 188.55 ms. These are medians of nine round totals after one warm-up. All 250 pairs passed a separate geometry check. [Individual timings and raw rounds](../benchmarks/v12-pc/warm.json)

The same modelling programs used **498 vs 1,663** text tokens with `o200k_base`. Adding the shared task, a JSON source field and the same success response gives **1,522 vs 2,765**. Model calls, tool discovery, retries, images and billing are outside the measurement. [Per-task counts and geometry checks](../benchmarks/v12-pc/tokens.json)

[Release checks](../benchmarks/v12-pc/release.json) passed on Rust 1.100.1 and 1.85.0, with 306 tests per profile and two dedicated hardware tests run separately on both NVIDIA and AMD. The [1.1 compatibility check](../benchmarks/v12-pc/migration.json) covered 684 requests and 32 styled exports. The glTF validator reported zero errors and warnings across 296 checks. Linux and macOS were not tested locally. [Detailed report in German](ergebnisse-1.2.md) · [Test instructions](../CONTRIBUTING.md)

## 1.1.0 on Windows x64

The [tide lantern](profiles.md) exercises the three new profile shapes, surface detail, emissive materials, absorption, refraction and a visible spotlight. Blender 5.3.0 and a local Godot 4.8 build both imported 153 meshes, 63,988 triangles, eight materials, five lights and one camera. Keep the look JSON for the native surface detail, atmosphere and bloom.

On a Ryzen 9 7950X, a [fixed world](../tools/measure/check_v11_world.py) with 36 distinct models, 144 placements and 1,133,568 placed triangles took **117.02 ms** to build and export with 1.1 versus **298.30 ms** with 1.0. With previews, the respective totals were **175.48 ms** and **417.30 ms**. These are medians of nine separate CLI runs after two warm-ups, with up to 32 workers. The view contained every instance at full detail. Parallel model builds and reuse of identical views account for the difference. Rendering the first image took about 57 ms with either version. All images were byte-identical. The GLB comparison ignored only the generator field. [Timing data](../benchmarks/v11-pc/world.json)

[Release checks](../benchmarks/v11-pc/release.json) passed with Rust 1.100.1 and 1.85.0, 294 tests per profile on each compiler. The [1.0 compatibility run](../benchmarks/v11-pc/migration.json) covered 684 requests and 32 styled outputs. The glTF validator reported zero errors and warnings across 294 outputs and 630 informational notices for unused tangents in surface tests. The Linux and macOS jobs were not run locally. [Full report in German](ergebnisse-1.1.md) · [Test instructions](../CONTRIBUTING.md)

## 1.0.0 on Windows x64

Local hardware was an AMD Ryzen 9 7950X with 32 logical processors. The [release checks](../benchmarks/v10-pc/release.json) ran with Rust 1.100.1 and 1.85.0 in debug and release, 268 tests in each run. The separate measurement project passed 13 tests in each profile on the current toolchain. The Linux and macOS jobs in the workflow were not run here. [Reproduction steps](../CONTRIBUTING.md) · [Full German report](ergebnisse-1.0.md)

### Simplification at the same triangle budgets

[Blender 5.3.0 and Theo](../benchmarks/v10-pc/decimate.json) used the same starting geometry and part budgets. Both hit each requested total. Four 512-pixel orthographic masks were checked after import. Loss is the worst fraction of changed pixels over the union of foreground pixels. Volume is the largest absolute relative change in any one part.

| Target | Theo silhouette | Blender silhouette | Theo volume | Blender volume |
| --- | ---: | ---: | ---: | ---: |
| Cart, 5,000 | 0.019% | 0.017% | 0.57% | 4.53% |
| Cart, 2,000 | 1.34% | 1.42% | 5.23% | 35.13% |
| Sphere, 240 | 1.39% | 1.20% | 0.07% | 1.60% |
| Pipe, 160 | 6.90% | 9.17% | under 0.01% | 2.98% |

All 106 cart parts survived. Blender matched the sphere and the 5,000-triangle cart silhouette more closely. At 2,000 triangles, the maximum displacement of a cart part's bounding plane was 0 mm for Theo and 10.63 mm for Blender. Four views cannot certify every feature or clearance.

With one warm-up and five measurements per model, the median Theo run for both cart levels took 108.24 ms including the process and output. Inside it, reference images and planning took 23.47 ms and reduction took 4.59 ms. For the two levels in an already running Blender, modifier evaluation alone took 5.78 and 6.05 ms, excluding import, planning, export and image checking. These timings cover different work. [Process startup](../benchmarks/v10-pc/startup.json) was measured separately.

### Storage and scaling

* A [texture test](../benchmarks/v10-pc/surface-import.json) reduced the full cart GLB from 896,092 to 414,820 bytes with 128-pixel tiles. Area-weighted base colour RMSE at triangle centroids after Blender import was 0.79% of the sRGB range. Finite samples can miss local artefacts.
* The [terrain test](../benchmarks/v10-pc/tiles.json) compared 112 shared edges on 64 tiles across three levels. All positions matched. The [Godot probes](../benchmarks/v10-pc/generators.json) checked terrain heights and the gate opening as well as importing the house and pine.
* In the [hamlet](../benchmarks/v10-pc/worlds.json), the full arrangement stores 45,472 triangles to represent 890,400 across 779 placements. The selected view draws 557,160 triangles in 667 placements. Its file is larger, 3.71 MB versus 3.22 MB, because it stores more distinct meshes. Blender verified both layouts. Godot checked 43 meshes across the levels and 40 collision shapes.
* At 50,000 copies of a pine, the full GLB is 12.44 MB. Median process time was 281.16 ms, with 129.51 MB median peak working set. The mixed hamlet took 643.55 ms and 25.89 MB. These are five complete local exports after warm-up, including Godot output, excluding preview rendering and import. Runtime frame rate was not measured.

### Compatibility and cost

* [684 old inputs and 32 styled comparisons](../benchmarks/v10-pc/checks.json) matched 0.5.0 after normalising embedded version metadata. In [16 timed tasks](../benchmarks/v10-pc/speed.json) the median 0.5-to-1.0 time ratio was 1.002. The known 96 agent jobs repeated their prior outcomes, including 24 intentional stops. All 27 MCP requests were checked locally.
* The Khronos validator reported zero errors and zero warnings across 288 file checks, counting variants and repeated models. The [630 informational messages](../benchmarks/v10-pc/surface-validator.json) all concern atlas tangent frames supplied without a normal map. Six [unlit colour tests](../benchmarks/v10-pc/color.json) matched Blender on 239,744 RGBA pixels. That comparison does not cover lit beauty renders.
* Across 24 [language tasks](../benchmarks/v10-pc/language.json), the short input used 534 tokens versus 2,136 for complete Blender scripts and 1,776 for fragments with setup excluded. The reductions were 75% and 69.93%. These are program costs only. The broader goals for total agent traffic remain open.

## Historical 0.5.0 measurements

These local Windows tests used an AMD Ryzen 9 7950X, 32 logical processors, Rust 1.100.1 and Blender 5.3.0. The comparison measures scripted geometry creation and file output on one computer. It does not measure a person working in the Blender interface or the time a language model needs to write a script.

### Parameter correction

The [test design](plan-0.5.md) specified ten correction families. The developer knew the families. The actual parameter draws were set aside before implementation. They are [public test inputs](../tools/measure/heldout_v05.json) now, so future runs on these inputs count as regression checks.

| Check | Result |
| --- | ---: |
| Solved within the assigned budget | 60 / 60 |
| Solved with the first proposed edit | 42 / 60 |
| Already correct, kept byte for byte | 12 / 12 |
| Expected stops with the specified outcome | 24 / 24 |

The 24 stops include six stalls, six exhausted edit budgets, six cases where the search had no other candidate, three time limits and three log budgets. Across all jobs the solver accepted 74 trials and rejected 76. The test harness repeated the original measurements and all trials in 246 fresh checks. [Responses](../benchmarks/v05-pc/agent/capture.json) · [Per-job evaluation](../benchmarks/v05-pc/agent/summary.json)

The optional MCP exchange took 44,181 text tokens using `o200k_base` including the handshake, discovery, all requests and full traces. Loading the skill, two reference documents and the command summary once brings that to 50,979. The CLI with compact results used 19,439 in total. The solver called no language model and sent no images to one. These counts describe the bytes exchanged as tokenized text. They are not estimates of reasoning costs.

The separate [locomotive job](../examples/agent/lok.json) took a median of 299.41 ms inside Theo across 21 runs after three warm-ups. This includes geometry checks and two fixed camera measurements per state. It excludes program startup, file export and presentation renders. [Raw timings](../benchmarks/v05-pc/lok-time.json) · [Blender reimport](../benchmarks/v05-pc/import-agent.json) · [glTF validation](../benchmarks/v05-pc/khronos-agent.json)

### Handcart with 106 parts

Each pair ran concurrently in two warmed processes. The controller used a shared start barrier and measured until it received a response. Each table cell is the median of 21 measurements after three warm-ups. The benchmark alternated Theo versions and repeated the Blender side for each. The largest measured start skew across included pairs was 16.5 microseconds.

| Construction path | Theo 0.4 | Blender paired with 0.4 | Theo 0.5 | Blender paired with 0.5 |
| --- | ---: | ---: | ---: | ---: |
| Direct data API, build | 8.41 ms | 5.94 ms | 1.51 ms | 6.00 ms |
| Direct data API, build and GLB | 20.06 ms | 25.09 ms | 7.98 ms | 25.44 ms |
| Standard operators, build | 9.86 ms | 146.70 ms | 1.86 ms | 147.34 ms |
| Standard operators, build and GLB | 26.05 ms | 200.32 ms | 9.63 ms | 199.73 ms |

The [direct data script](../tools/measure/wagon_data.py) shares 17 meshes across 106 objects. Comparing the unrounded medians against that script gives a 3.98× ratio for construction and 3.19× including file output in favor of Theo 0.5. The [standard operator script](../tools/measure/wagon.json) is substantially slower. Using only that script would overstate the difference.

Independent imports found all 106 parts in each export. Triangulation differs, with 7,524 triangles from Theo and 7,436 from Blender. The largest sampled surface distance was about 0.122 micrometres. A sample is not a bound on every surface point. [All paired results and validation](../benchmarks/v05-pc/paired.json)

In separate [Theo-only runs](../benchmarks/v05-pc/speed.json) building 32 simple boxes took 0.173 ms in 0.4 and 0.181 ms in 0.5. A single sphere was nearly unchanged. The benefit is concentrated in assemblies with enough independent work. `THEO_JOBS` sets the maximum number of modeling threads. [Worker counts and timings](../benchmarks/v05-pc/workers.json)

### Repeat the checks

These commands start from a clean checkout with Python 3.10 or later, Node.js, npm and Rust 1.95 or newer for the optional measurement tool. The CLI itself supports Rust 1.85. Use `python3` on systems where `python` is not Python 3. On Windows append `.exe` to the executable names.

```sh
cargo build --release --locked
cargo build --manifest-path tools/measure/Cargo.toml --release --locked --bins
cargo test --workspace --locked --release
cargo test --manifest-path tools/measure/Cargo.toml --locked --release
python -B tools/measure/check_v05_contract.py target/release/theo tools/measure/target/release/theo-measure --cases tools/measure/heldout_v05.json -o checks
npm ci --prefix tools/validate --ignore-scripts --no-fund --no-audit
node tools/validate/agent.cjs target/release/theo locomotive-checks
```

Choose fresh output directories for each repeat. For an independent check with Blender in your path, run the following command after the validator.

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v05_lok.py -- locomotive-checks import.json
```

The historical comparisons also require a separately built 0.4.0 executable. This source tree starts at 0.5.0. The stored benchmark metadata uses descriptive version labels for earlier development snapshots. Measurement values, program digests, test inputs and response bodies are retained. The [German protocol](benchmarks.md) includes the complete reproduction commands and the [extended report](ergebnisse-0.5.md) covers the migration and image comparisons. Older reports describe their original test dates. See [LICENSE](../LICENSE) for the current source license.
