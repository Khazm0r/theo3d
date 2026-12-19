# Theo3D 0.5.0 measurements

These local Windows tests used an AMD Ryzen 9 7950X, 32 logical processors, Rust 1.100.1 and Blender 5.3.0. The comparison measures scripted geometry creation and file output on one computer. It does not measure a person working in the Blender interface or the time a language model needs to write a script.

## Parameter correction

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

## Handcart with 106 parts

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

## Repeat the checks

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
