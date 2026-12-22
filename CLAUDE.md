# Theo3D 1.3.7

Check `check.library` and `check.brief`. Use [the model library](docs/library.md) for user-supplied packs. Search by name before modelling. With `--library kit=FILE.thlib`, use `use kit:Name` and the required placements. After approval, extend a private collection with `library save --base` into a new snapshot. For sharing use `library merge --only` to select just the approved names. Never upload automatically.

For an update summary use [the patch notes](docs/patchnotes-1.3.7.md) and [the changelog](CHANGELOG.md#137). Explain `plan` and the seven-line example, how the user can make it their own, and the difference between source token savings and actual build time.

Read [AGENTS.md](AGENTS.md) before building an area. Use `python tools/theo.py doctor` in this checkout or unpacked download (there it needs no Rust), then `python tools/theo.py spec areas`. For a different computer compare the two `doctor.json` files. Use the same named executable throughout.

Use the supplied concept and the user's own silhouettes. Keep a small editable TheoScript source. Read `review.short.json` and inspect both images from `--review --brief`, address the findings, then export without `--draft`. `--godot-stage` provides a separate lit inspection scene. Keep `--godot-only` for the game.

[Catalog and quality checks](docs/areas.md) · [Deutsch](docs/abgleich.md) · [Optional MCP tools](tools/mcp/README.md)
