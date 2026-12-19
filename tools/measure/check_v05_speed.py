"""Alternate two independent, already running CLIs. Reject every output mismatch."""
import argparse
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import math
import os
import subprocess as sp
import tempfile
from time import perf_counter_ns

from check_v03_migration import model

ROOT = Path(__file__).resolve().parents[2]


def compact(name):
    lines = (ROOT / "examples" / (name + ".theo")).read_text(encoding="utf-8").splitlines()
    return ";".join(s.strip() for s in lines if s.strip() and not s.lstrip().startswith("#"))


CASES = {
    "cube": "b",
    "box32": "b.5 2 .3!32@x2",
    "posts": "c.5 3 48!16@x2",
    "wagon": compact("handwagen-kurz"),
    "sphere": "s1 72 36",
    "rack": "v3;row(c(.5,3,48),16,x(2))",
    "clock": compact("himmelsuhr"),
    "cogs": "c1 1 96!96@x3",
}


def request(p, line):
    begin = perf_counter_ns()
    p.stdin.write(line)
    p.stdin.flush()
    reply = p.stdout.readline()
    delta = perf_counter_ns() - begin
    return json.loads(reply), delta


def series(exes, versions, program, output, n, jobs=None):
    query = program.encode("utf-8") + b"\n"
    before = None
    samples = [[] for _ in exes]
    with tempfile.TemporaryDirectory() as temp, ExitStack() as stack:
        paths = [Path(temp) / f"model-{i}.glb" for i in range(len(exes))]
        procs = []
        for i, (exe, path) in enumerate(zip(exes, paths)):
            args = [exe, "-i"] + (["-o", path] if output else [])
            env = dict(os.environ)
            if jobs:
                env["THEO_JOBS"] = str(jobs[i])
            else:
                env.pop("THEO_JOBS", None)
            proc = stack.enter_context(sp.Popen(args, stdin=sp.PIPE, stdout=sp.PIPE, env=env))
            stack.callback(proc.terminate)
            procs.append(proc)
        for iteration in range(-3, n):
            order = list(range(len(procs)))
            for i in order if iteration % 2 else order[::-1]:
                proc = procs[i]
                triangles, elapsed = request(proc, query)
                assert type(triangles) is int and triangles > 0, triangles
                digest = sha256(model(paths[i].read_bytes(), "glb", versions[i].split()[1])).hexdigest() if output else None
                if before is None:
                    before = triangles, digest
                assert (triangles, digest) == before
                if iteration >= 0:
                    samples[i].append(elapsed)
        stats = [request(p, b"?\n")[0] for p in procs]
        assert all(s == stats[0] for s in stats)
        for p in procs:
            p.stdin.close()
            assert p.wait(timeout=30) == 0
    ranks = lambda v, q: sorted(v)[math.ceil(len(v)*q)-1]
    med = [ranks(v, .5) for v in samples]
    return dict(parts=len(stats[0]["parts"]), triangles=before[0], hash=before[1],
                median_ns=med, ratio=med[0]/med[-1], p95_ns=[ranks(v, .95) for v in samples], ns=samples)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path, nargs="+")
    p.add_argument("-o", type=Path, required=True)
    p.add_argument("-n", type=int, default=21)
    p.add_argument("--cases", nargs="+", choices=CASES)
    p.add_argument("--jobs", nargs="+", type=int, help="thread sweep of one CLI")
    args = p.parse_args()
    assert 0 < args.n <= 1000
    exes = [x.resolve() for x in args.exe]
    if args.jobs:
        assert len(exes) == 1 and all(0 < j <= 32 for j in args.jobs)
        exes *= len(args.jobs)
    versions = [sp.check_output([x, "--version"]).decode().strip() for x in exes]
    rows = []
    for name in args.cases or CASES:
        for mode in ("build", "glb"):
            r = series(exes, versions, CASES[name], mode == "glb", args.n, args.jobs)
            print(name, mode, r["parts"], r["triangles"],
                  [round(x/1e6, 4) for x in r["median_ns"]], round(r["ratio"], 3), flush=True)
            rows.append(dict(name=name, mode=mode, **r))
    doc = dict(versions=versions, n=args.n, jobs=args.jobs, skip=3, rows=rows)
    args.o.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
