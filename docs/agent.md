# Correct a model against explicit goals

A job combines an existing model, a list of editable numeric bindings and a set of measurements. The solver runs locally. It cannot invent parts, judge style or infer manufacturing constraints. You can hand a job to the command line directly or send it through the optional [MCP tool](../tools/mcp/README.md).

## Start with one number

Save this as `cube.json`. The model describes a cube with a side of 4 mm. The target is 12 mm. Length measurements use metres, so the target is `0.012`. The grid for `w` uses the original binding's unit.

```json
{
  "v": 1,
  "model": "v3;w=4mm;b(w)",
  "edit": { "w": [1, 20, 1] },
  "goals": [{ "metric": "size.x", "target": 0.012, "tol": 1e-8 }]
}
```

```sh
theo agent cube.json --check
theo agent cube.json --trace --source -o cube.glb
```

The first command measures the input. Its exit code is 4 because the requested size has not been reached. The second command should return `"stop":"solved"`, report `"source":"v3;w=12mm;b(w)"` and save a GLB. A target path may be replaced on success. Use a fresh path for each result you need to keep.

- The three entries for `w` are the minimum, maximum and step. The initial value must lie on the grid.
- Specify either `model` or a separate `-f file.theo`. Use `theo agent -` to read a job from standard input.
- A goal accepts a target with optional tolerance, a lower bound, an upper bound or both bounds. Use `via` to narrow which parameters can suggest an edit. Use `via: []` to monitor and protect a goal.
- `got` follows the order of `goals`. Each item in `open` explains an unmet requirement. `--trace` records changes, including attempts the solver rejected. `--source` returns the best valid program when one exists.
- `size.x` measures an extent. `gap.x` measures the second part's minimum minus the first part's maximum. `offset.x` measures the difference between their centers. For screen measurements, use fixed orthographic views. Visible size can change with occlusion.

## Keep the center fixed

```sh
theo agent examples/agent/abstand.json --trace --source
```

The [two boxes](../examples/agent/abstand.json) must leave a 30 mm gap while staying centered as a pair. Moving either box alone violates the centering requirement. A joint proposal puts the centers at −16 mm and +16 mm. The trial log lets an agent distinguish an attempted change from an accepted one.

## Pause, replay and inspect the evidence

Use an empty working directory for outputs or choose new names. Run from the repository root for these example paths.

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --steps 2 --checkpoint progress.json
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --resume progress.json --trace --evidence evidence -o lok.theo
```

The first call deliberately pauses with code 4. The second rechecks the recorded steps, completes the remaining work and writes comparison images for the front and top cameras. The `evidence` directory must be new. It includes the input, the best model, a JSON report, previews and 16-bit object ID images. Zero means background. Follow `id_from_1` in the report to identify parts. Keep the model, the job and the program version the same when resuming. Budgets may increase.

## Handle failures in a controller

| Exit code | Meaning | Typical response |
| --- | --- | --- |
| 0 | All specified goals met | Check the returned values and use the result. |
| 2 | Invalid input, arguments or replay | Read the diagnostic and fix the source or job. |
| 3 | File error | Check access and output paths. |
| 4 | Open goals or requested pause | Read `stop` and `open`. Resume or change the search space if appropriate. |

Every trial checks the geometry, the precision needed for GLB and all goals. Once the model is valid, an edit must decrease at least one distance to its allowed interval and increase none. This can leave a goal unsolved if an intermediate regression would be necessary. A job that stops early exports an incomplete valid result only with `--best`. See the [unreachable goal](../examples/agent/grenze.json) for an example.

The default budget permits 48 changed literals, 16 consecutive trials without progress, 16,384 units of change-log text and 30,000 milliseconds. Rejected edits count. The log limit uses a conservative UTF-8 byte bound, separate from a model provider's token bill. Time is checked between steps. A single step can exceed it. File export and evidence rendering sit outside this timer. Use a process deadline if a hard stop is required.

## Connect a tool client

Run `python -I -B tools/mcp/theo_mcp.py --theo /absolute/path/to/theo` using Python 3.10 or later. On Windows supply the absolute path to the executable including `.exe`. Configure the client with an absolute script path as well. The server communicates over standard input and output and offers `theo_correct` for inline jobs. It does not expose a network listener or let requests choose file paths. Run the [adapter test](../tools/measure/check_v05_mcp.py) to exercise it locally.

For the full measurement vocabulary use `theo spec agent goals budget` or see the [detailed German reference](../skills/theo/references/agent.md).
