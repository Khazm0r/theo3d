# Contributing to Theo3D

The executable and library crates share one Rust workspace. The measurement tools have a separate lockfile. Start small. An issue report should include the installed version, a minimal input, the command, expected and actual output and the status code. Remove private models, paths and credentials before sharing.

## Core checks

Use a native linker, stable Rust and the committed lockfile. The CLI supports Rust 1.85.0 and newer. Rustfmt and Clippy use the stable toolchain.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --workspace --release --locked
cargo doc --workspace --no-deps --locked
cargo build --release --locked
target/release/theo info --check
```

On Windows the executable is `.\target\release\theo.exe`. To test the minimum version separately use `cargo +1.85.0 test --workspace --locked` and repeat with `--release`. The optional `tools/measure/Cargo.toml` project needs Rust 1.95 or newer.

## Examples and interchange

Use Python 3.10 or later and Node.js with npm for the optional test scripts. Use `python3` if your platform does not provide `python`. Choose new output paths for each run. These tools never need to be installed to use the modelling CLI.

```sh
npm ci --prefix tools/validate --ignore-scripts --no-audit --no-fund
python -B tools/measure/check_examples.py target/release/theo
python -B tools/measure/check_sculpt.py target/release/theo
node tools/validate/brushes.cjs target/release/theo
python -B tools/measure/check_v13_render.py target/release/theo
python -B tools/measure/check_generators.py target/release/theo -o out/generators --node node
node tools/validate/schemas.cjs out/generators
python -B tools/measure/check_tiles.py target/release/theo
python -B tools/measure/check_surfaces.py target/release/theo -o out/surfaces --node node
python -B tools/measure/check_world.py target/release/theo -o out/worlds --node node
```

The guide test checks fixed command arguments against the source documentation and runs them in new temporary folders. It renders previews and may take a few minutes on slower CPUs. The schema check uses Ajv 8 and the GLB checks use the Khronos validator. Both are pinned under `tools/validate`. See the [CI workflow](.github/workflows/ci.yml) for the other checks.

For real engine imports, supply `--godot PATH_TO_GODOT_4` to the generator, surface or world check. The surface and world checks also accept `--blender PATH_TO_BLENDER`. The scene and probe run in separate projects. Use your own clean directories. Do not rely on an open editor session as a test environment. `python tools/engine/actors.py GODOT_EXE FOLDER` checks a Godot export with figures from Anima.

## Hardware checks and paired measurements

The default test suite validates shader code without opening a GPU. A CPU-only build can run the standard tests with `cargo test --workspace --locked --no-default-features`. For a real hardware run, use a Vulkan ray-query device and the normal release binary. The optional process variable `THEO_GPU` selects a device by name. See [the device guide](docs/gpu.md).

```sh
cargo test -p theo-render --features gpu --release --locked hardware_ -- --ignored --nocapture
python -B tools/measure/check_v13_render.py target/release/theo --hardware --full
python -B tools/measure/check_sculpt.py target/release/theo --hardware
python -B tools/measure/check_v13_noise.py target/release/theo --device gpu
python -B tools/measure/check_v12_devices.py target/release/theo
python -B tools/measure/check_v12_render.py target/release/theo render.json --jobs 28 --count 5
```

The [fern check](tools/measure/check_sculpt.py) compares central, world-space normal pixels from the plain, sculpted and baked models. It checks matching target silhouettes and every projection level. The [brush check](tools/validate/brushes.cjs) compares each browser brush against the validated native OBJ vertices.

The [watermill check](tools/measure/check_v13_render.py) compares thread counts and two points in time, checks unchanged GLBs and can compare CPU and GPU pixels. The [sampling experiment](tools/measure/check_v13_noise.py) uses the same scene without denoising. Its reference images are estimates. Allow extra time on the CPU.

For the optional paired tests, put your release `theo`, `blender` and `theo-measure` executables on PATH. The measurement tool has a separate manifest. Use an idle system for timings. The Blender jobs run Python from the local fixtures, so review the checkout before running them. No model or network service is involved in the measurements.

```sh
cargo build --manifest-path tools/measure/Cargo.toml --release --locked --bins
python -B tools/measure/check_v12_tokens.py out/tokens.json
python -B tools/measure/check_v12_warm.py out/warm.json --jobs 28 --count 9
```

The first script validates both exports before counting the programs and two standardised request formats. The second runs the same jobs with both processes open and checks every GLB pair independently. Keep the results separate from whole-session token usage and from cold launch timings.

## Change checklist

1. Add a minimal failing example, a successful counterpart and an explicit budget or precision boundary where appropriate.
2. Keep the [process contract](docs/cli.md) and its editor schemas aligned. Check malformed inputs, status codes, output replacement and staging. Document any deliberate incompatibility.
3. For geometry changes check winding, manifoldness, dimensions and the actual exported data. A triangle count or PNG alone is insufficient. Verify both whole objects and individual parts.
4. For performance claims publish hardware, invocation, versions, repetitions, warm-up, quality gates and failure cases. Keep cold process startup, work inside a running process and final file production separate. The [measurement notes](docs/benchmarks.md) explain the prior comparisons.
5. Keep generated project folders, build products, caches, personal paths and raw logs out of the source tree. Commit reproducible inputs and compact, reviewed reports.

The local examples are provided under the [project license](LICENSE). Keep third-party attributions with any new dependencies.
