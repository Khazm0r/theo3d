"""Interleave Theo 0.4 and 0.5 against warm, concurrently started Blender runs."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import math
import os
import shutil
import statistics
import subprocess as sp
from threading import Barrier
from time import perf_counter_ns as ns

from check_v03_migration import model

HERE = Path(__file__).resolve().parent
MODES = ("operators", "operators-glb", "data", "data-glb")


def digest(f):
    return sha256(f.read_bytes()).hexdigest()


def read(proc, key):
    while True:
        line = proc.stdout.readline()
        if not line:
            raise OSError("unexpected end of Blender output")
        if line.startswith(key):
            return json.loads(line[len(key):])


def series(bins, out, mode, n):
    export = mode.endswith("-glb")
    fixture = json.loads((HERE / "wagon.json").read_bytes())[0]
    code = (HERE / "wagon_data.py").read_text(encoding="utf-8") if mode.startswith("data") else fixture["blender"]
    b_cmd = (json.dumps([mode, code])+"\n").encode()
    t_cmd = fixture["theo"].encode()+b"\n"
    rows = []
    glb = out / (mode + "-blender.glb")
    env = dict(os.environ)
    env.pop("THEO_JOBS", None)
    with ExitStack() as stack, ThreadPoolExecutor(2) as pool:
        def spawn(args):
            proc = stack.enter_context(sp.Popen(args, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.STDOUT, env=env))
            stack.callback(proc.terminate)
            return proc
        paths = {v: out / f"{mode}-{v}-theo.glb" for v in bins}
        theo = {key: spawn([exe, "-i"] + (["-o", paths[key]] if export else [])) for key, exe in bins.items()}
        for p in theo.values():
            p.stdin.write(b"?t\n")
            p.stdin.flush()
            assert json.loads(p.stdout.readline())["err"] == "no_result"
        bl = spawn(["blender", "-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "1",
                    "-t", "32", "--python", HERE / "wagon_blender.py", "--", glb])

        def request(proc, cmd, barrier, blender):
            barrier.wait()
            start = ns()
            proc.stdin.write(cmd)
            proc.stdin.flush()
            answer = read(proc, b"RACE_DONE ") if blender else proc.stdout.readline()
            end = ns()
            return start, end-start, answer

        for i in range(-3, n):
            order = list(bins)
            for v in order if i % 2 else reversed(order):
                assert read(bl,b"RACE_READY ") == "5.3.0"
                sync = Barrier(2,timeout=10)
                a = pool.submit(request, theo[v], t_cmd, sync, False)
                b = pool.submit(request, bl, b_cmd, sync, True)
                ta, t, answer = a.result(timeout=30)
                ba, elapsed, internal = b.result(timeout=30)
                assert answer.strip() == b"7524" and elapsed >= internal[2] >= internal[1]
                row = dict(index=i, version=v, theo_ns=t, blender_ns=elapsed, skew_ns=ba-ta,
                           blender_build_ns=internal[1], blender_total_ns=internal[2])
                if export:
                    row.update(theo_sha256=digest(paths[v]), blender_sha256=digest(glb))
                rows.append(row)
        for p in theo.values():
            p.stdin.close()
        bl.stdin.write(b"end\n")
        bl.stdin.close()
        bl.stdout.read()
        for p in [*theo.values(), bl]:
            assert p.wait(timeout=20)==0
    if export:
        assert len({r["blender_sha256"] for r in rows})==1
        assert len({model(paths[v].read_bytes(), "glb", v) for v in bins}) == 1
        for v in bins:
            assert len({r["theo_sha256"] for r in rows if r["version"] == v}) == 1
    summary = {}
    for v in bins:
        kept = [r for r in rows if r["index"] >= 0 and r["version"] == v]
        def values(key):
            return sorted(r[key] for r in kept)
        t = statistics.median(values("theo_ns"))
        b = statistics.median(values("blender_ns"))
        summary[v] = dict(theo_ns=t,blender_ns=b,ratio=b/t, n=len(kept),
                          theo_p95=values("theo_ns")[math.ceil(.95*n)-1],
                          blender_p95=values("blender_ns")[math.ceil(.95*n)-1],
                          max_skew_ns=max(abs(x) for x in values("skew_ns")),
                          theo_first=sum(r["theo_ns"]<r["blender_ns"]+r["skew_ns"] for r in kept))
        print(mode,v,round(t/1e6,4),round(b/1e6,4),round(b/t,3),flush=True)
    return dict(medians=summary, rows=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("measure", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("-n", type=int, default=21)
    args = parser.parse_args()
    assert 1 <= args.n <= 1000
    out = args.out.resolve()
    out.mkdir(exist_ok=False)
    bins = {"0.4.0":args.old.resolve(strict=True),"0.5.0":args.new.resolve(strict=True)}
    for v,exe in bins.items():
        assert sp.check_output([exe, "--version"]).decode().strip() == "theo "+v
    report = dict(blender=sp.check_output(["blender","--version"]).decode().splitlines()[0],
                  binaries={v:digest(p) for v,p in bins.items()}, count=args.n, warmup=3,
                  fixture=digest(HERE / "wagon.json"), data_api=digest(HERE / "wagon_data.py"))
    samples={}
    for mode in MODES:
        samples[mode]=series(bins, out, mode, args.n)
    report["modes"]=samples
    ids=[]
    for mode in MODES:
        if mode.endswith("-glb"):
            for v in bins:
                key=f"{mode}-{v}"
                ids.append(key)
                shutil.copyfile(out / (mode+"-blender.glb"), out / (key+"-blender.glb"))
    check = json.loads(sp.check_output([args.measure.resolve(strict=True),"compare",out,*ids], timeout=180))
    report["validation"]=check
    assert len(check["checks"])==len(ids) and all(r["ok"] for r in check["checks"].values())
    (out/"report.json").write_bytes((json.dumps(report,indent=2)+"\n").encode())


if __name__ == "__main__":
    main()
