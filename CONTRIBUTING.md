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
python -B tools/measure/check_generators.py target/release/theo -o out/generators --node node
node tools/validate/schemas.cjs out/generators
python -B tools/measure/check_tiles.py target/release/theo
python -B tools/measure/check_surfaces.py target/release/theo -o out/surfaces --node node
python -B tools/measure/check_world.py target/release/theo -o out/worlds --node node
```

The guide test checks fixed command arguments against the source documentation and runs them in new temporary folders. It renders previews and may take a few minutes on slower CPUs. The schema check uses Ajv 8 and the GLB checks use the Khronos validator. Both are pinned under `tools/validate`. See the [CI workflow](.github/workflows/ci.yml) for the other checks.

For real engine imports, supply `--godot PATH_TO_GODOT_4` to the generator, surface or world check. The surface and world checks also accept `--blender PATH_TO_BLENDER`. The scene and probe run in separate projects. Use your own clean directories. Do not rely on an open editor session as a test environment.

## Change checklist

1. Add a minimal failing example, a successful counterpart and an explicit budget or precision boundary where appropriate.
2. Keep the [process contract](docs/cli.md) and its editor schemas aligned. Check malformed inputs, status codes, output replacement and staging. Document any deliberate incompatibility.
3. For geometry changes check winding, manifoldness, dimensions and the actual exported data. A triangle count or PNG alone is insufficient. Verify both whole objects and individual parts.
4. For performance claims publish hardware, invocation, versions, repetitions, warm-up, quality gates and failure cases. Keep cold process startup, work inside a running process and final file production separate. The [measurement notes](docs/benchmarks.md) explain the prior comparisons.
5. Keep generated project folders, build products, caches, personal paths and raw logs out of the source tree. Commit reproducible inputs and compact, reviewed reports.

The local examples are provided under the [project license](LICENSE). Keep third-party attributions with any new dependencies.
