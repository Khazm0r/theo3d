"""Time the same 25 GLB tasks as check_v12_tokens in two warm processes.

Run with a reviewed checkout only. The Blender worker executes the local
fixture text. It accepts only the 25 predefined programs, never a command
from a network source. Both sides start each job with an empty output slot.
Model checks, process startup and resetting the Blender scene are unscored.
"""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import statistics
import subprocess as sp
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from check_v12_tokens import FOOTER, compact, inputs, run, which

READY = b"V12_WARM_READY"
DONE = b"V12_WARM_DONE"


def worker():
    import bpy
    fixtures, _ = inputs()
    local = {row["blender"]["program"] for row in fixtures}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    while True:
        if len(bpy.context.scene.objects) or Path("x.glb").exists():
            raise ValueError("nonempty scene or stale output")
        print(READY.decode(), flush=True)
        packet = sys.stdin.buffer.readline()
        if not packet:
            break
        requested = json.loads(packet)
        if requested not in local:
            raise ValueError("unknown fixture")
        exec(requested + FOOTER, {"bpy": bpy})
        print(DONE.decode(), flush=True)
        # Wait for the controller to move x.glb before preparing the
        # next empty scene. No cleanup work overlaps a measured request.
        if sys.stdin.buffer.readline() != b"reset\n":
            raise ValueError("missing reset")
        for obj in list(bpy.data.objects):
            bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.orphans_purge(do_recursive=True)


def receive(proc, marker):
    tail = []
    while True:
        line = proc.stdout.readline()
        if not line:
            raise RuntimeError(marker, tail[-6:])
        if line.strip() == marker:
            return
        tail.append(line)


def transmit(proc, data):
    proc.stdin.write(data)
    proc.stdin.flush()


def one(folder, proc, row, engine, root):
    key = row["id"] + "-" + engine
    blender = engine == "blender"
    text = row[engine]["program"]
    if blender:
        text = compact(text)
    if "\n" in text or "\r" in text:
        raise ValueError("multiline wire packet")
    query = text.encode("utf-8") + b"\n"
    out = folder / "x.glb"
    if out.exists():
        raise FileExistsError(out)
    start = time.perf_counter_ns()
    transmit(proc, query)
    if blender:
        receive(proc, DONE)
    else:
        status = proc.stdout.readline()
    ns = time.perf_counter_ns() - start
    if not blender and not (type(json.loads(status)) is int and json.loads(status) > 0):
        raise RuntimeError(key, status)
    out.replace(root / (key + ".glb"))
    if blender:
        transmit(proc, b"reset\n")
        receive(proc, READY)
    return ns


def measure(args, apps, counter, rows, home):
    keys = [row["id"] for row in rows]
    commands = {
        "theo": [apps["theo"], "-i", "-o", "x.glb"],
        "blender": [apps["blender"], "-b", "--factory-startup", "--disable-autoexec",
                    "--python-exit-code", "1", "-t", str(args.jobs), "--python", str(Path(__file__).resolve()),
                    "--", "--worker"],
    }
    folders = {k: home / k for k in apps}
    workers = {}
    env = dict(os.environ, THEO_JOBS=str(args.jobs), PYTHONDONTWRITEBYTECODE="1")
    for option in ("CONFIG", "EXTENSIONS", "SCRIPTS", "DATAFILES"):
        env["BLENDER_USER_" + option] = str(home / ("isolated-" + option))
    samples = []
    checks = []
    with ExitStack() as stack:
        for engine, command in commands.items():
            f = folders[engine]
            f.mkdir()
            proc = stack.enter_context(sp.Popen(command, stdin=sp.PIPE, stdout=sp.PIPE,
                                               stderr=sp.STDOUT, cwd=f, env=env))
            stack.callback(proc.terminate)
            workers[engine] = proc
        receive(workers["blender"], READY)
        for i in range(-1, args.count):
            dest = home / str(i)
            dest.mkdir()
            times = {}
            # Cycle the first case to distribute any order effects.
            start = (i * 7) % len(rows)
            for j, row in enumerate(rows[start:] + rows[:start]):
                order = list(commands)
                if (i + j) % 2:
                    order.reverse()
                times[row["id"]] = {k: one(folders[k], workers[k], row, k, dest) for k in order}
            result = json.loads(run([counter, "compare", dest, *keys]).stdout)
            if set(result["checks"]) != set(keys) or not all(c["ok"] for c in result["checks"].values()):
                raise ValueError("geometry gate failed", i)
            checks.append(len(result["checks"]))
            totals = {k: sum(item[k] for item in times.values()) for k in commands}
            samples.append(dict(iteration=i, jobs_ns=times, sum_ns=totals))
            print("verified", i, totals, flush=True)
        for proc in workers.values():
            proc.stdin.close()
            proc.stdout.read()
            if proc.wait(timeout=45):
                raise RuntimeError("worker failed")
    return samples, checks


def summary(data):
    med = statistics.median(data)
    return dict(median_ns=med, min_ns=min(data), max_ns=max(data),
                mad_ns=statistics.median(abs(x - med) for x in data))


def main(args):
    target = args.output.resolve()
    if target.exists() or not (1 <= args.jobs <= 32 and 1 <= args.count <= 99):
        raise ValueError("need a new output file, 1..32 workers and 1..99 repetitions")
    target.parent.mkdir(exist_ok=True, parents=True)
    apps = {name: which(name) for name in ("theo", "blender")}
    versions = {name: run([path, "--version"]).stdout.decode().splitlines()[0] for name, path in apps.items()}
    tasks, hashes = inputs()
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        samples, checked = measure(args, apps, which(args.counter), tasks, Path(tmp))
    scored = [s for s in samples if s["iteration"] >= 0]
    totals = {k: summary([r["sum_ns"][k] for r in scored]) for k in apps}
    cases = {row["id"]: {k: summary([r["jobs_ns"][row["id"]][k] for r in scored])
                         for k in apps} for row in tasks}
    wins = sum(r["theo"]["median_ns"] < r["blender"]["median_ns"] for r in cases.values())
    result = dict(versions=versions, fixtures=hashes, workers=args.jobs, count=args.count, warmups=1,
                  method="Local program over stdin to completed GLB and response. Both processes warm. "
                         "No Theo graph cache. No startup, scene reset, file move or validation time.",
                  verified_pairs=checked, faster_theo_by_case=wins, totals=totals, cases=cases, samples=samples)
    target.write_text(json.dumps(result, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print("ok", wins, totals)


if __name__ == "__main__":
    if "--" in sys.argv and sys.argv[sys.argv.index("--") + 1:] == ["--worker"]:
        worker()
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("output", type=Path)
        parser.add_argument("--count", type=int, default=9)
        parser.add_argument("--jobs", type=int, default=28)
        parser.add_argument("--counter", default="theo-measure")
        main(parser.parse_args())
