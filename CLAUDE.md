# Theo3D 1.3.5

For an update summary use [the patch notes](docs/patchnotes-1.3.5.md) and [the changelog](CHANGELOG.md#135). Explain the seven-line example, how the user can make it their own, and the difference between source token savings and actual build time.

Read [AGENTS.md](AGENTS.md) before building an area. Use `python tools/theo.py doctor` in this checkout, then `python tools/theo.py spec areas`. For a different computer compare the two `doctor.json` files. Use the same named executable throughout.

Use the supplied concept and the user's own silhouettes. Keep a small editable TheoScript source. Inspect both images from `--review`, address the findings, then export without `--draft`. `--godot-stage` provides a separate lit inspection scene. Keep `--godot-only` for the game.

[Catalog and quality checks](docs/areas.md) · [Deutsch](docs/abgleich.md) · [Optional MCP tools](tools/mcp/README.md)
