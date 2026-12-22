# Publish a release

[The release workflow](../.github/workflows/release.yml) builds the finished downloads for Windows, macOS and Linux, unpacks and tests each one on its own system and publishes them together.

1. Set the version in `Cargo.toml`, run `cargo build --release` once so that `Cargo.lock` follows, and update the version in the guides. Move the entries in `CHANGELOG.md` and write `docs/patchnotes-<version>.md`. This file becomes the text of the release.
2. Merge to the default branch and wait until the checks pass.
3. Start **Actions → Release → Run workflow** once. This builds and tests all packages and publishes nothing. The files stay attached to the run for 14 days.
4. Tag that commit and push the tag:

```sh
git tag v<version>
git push origin v<version>
```

The tag must match `Cargo.toml`. The release first exists as a draft. It becomes public after all three packages and `SHA256SUMS.txt` have been uploaded and compared.

If one system fails or no Mac runner is available, nothing is published. Use **Re-run failed jobs**. A leftover draft is replaced, a published release is never changed. After a mistake in the source, delete the tag with `git push --delete origin v<version>`, fix it and tag again.

## Build a package yourself

```sh
cargo build --release --locked
python tools/package.py build linux-x64 --exe target/release/theo -o out/packages
python -B tools/measure/check_package.py out/packages/theo3d-<version>-linux-x64.tar.gz
```

Use `windows-x64` or `macos-universal` on the other systems. [tools/package.py](../tools/package.py) lists what goes into a package. It takes only files known to Git, so commit or stage new ones first.

The workflow uses a static C runtime for Windows and one file for both kinds of Mac. For Linux it links with Zig against glibc 2.17. A static musl build could not load the Vulkan driver. The files are not signed with a paid certificate. GitHub records where they were built:

```sh
gh attestation verify theo3d-<version>-windows-x64.zip --repo Khazm0r/theo3d
```
