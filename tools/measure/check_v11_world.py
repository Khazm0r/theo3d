"""Replay a world containing 36 distinct insulator stacks on two Theo CLIs.

This is a fixed single-level workload. There is no simplification, culling or
texture atlas. The view and complete export must agree. Keep the two executables
and the generated JSON on the same local disk. Run on an otherwise idle machine.
Only Python's standard library is needed. The script writes JSON to stdout.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import struct
import subprocess
import tempfile
import time


def make():
    protos = []
    places = []
    for i in range(36):
        name = f"Stack{i:02d}"
        parts = [
            dict(id="Core", shape={"cylinder": {"radius": 0.195, "height": 2.46, "segments": 48}}),
        ]
        for j in range(20):
            radius = round(0.237 + i * 0.002 + (j % 4) * 0.008, 5)
            ring = dict(major=radius, minor=0.048, segments=24, rings=8)
            offset = round(0.112 * (j - 9.5), 5)
            parts.append(dict(id=f"Turn{j:02d}", shape={"torus": ring},
                              ops=[dict(move=[0, 0, offset])]))
        materials = [dict(parts=["Turn*"], color="387e87", roughness=0.29),
                     dict(parts=["Core"], color="b58039", metal=0.82)]
        protos.append(dict(id=name, model=dict(v=1, parts=parts),
                            look=dict(materials=materials)))
        for k in range(4):
            x = i % 6 + 6 * (k % 2)
            y = i // 6 + 6 * (k // 2)
            places.append(dict(id=name, at=[x - 5.5, y - 5.5, 1.23]))
    return dict(v=1, seed=198, chunk=16, view=[7, -16, 10], far=100,
                prototypes=protos, place=places)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def content(path):
    data = path.read_bytes()
    magic, version, size, n, typ = struct.unpack_from("<4sIII4s", data)
    assert (magic, version, size, typ) == (b"glTF", 2, len(data), b"JSON")
    doc = json.loads(data[20:20+n])
    del doc["asset"]["generator"]
    return doc, hashlib.sha256(data[20+n:]).hexdigest()


def describe(rows):
    fields = rows[0].keys()
    return {f: statistics.median(r[f] for r in rows) for f in fields}


def main(o):
    assert o.count > 0 and o.warm > 0 and 1 <= o.jobs <= 32
    bins = {name: Path(shutil.which(exe) or exe).resolve(strict=True)
            for name, exe in (("old", o.old), ("new", o.new))}
    versions = {k: subprocess.check_output([v, "--version"], text=True).strip()
                for k, v in bins.items()}
    for k, v in (("old", "theo 1.0."), ("new", "theo 1.1.")):
        assert versions[k].startswith(v), versions
    jobs = {"old": o.jobs, "new": o.jobs, "single": 1}
    env = dict(os.environ)
    cases = [(v, p) for v in jobs for p in (False, True)]
    measurements = {}
    geometry = None
    beauty = None
    order = []
    with tempfile.TemporaryDirectory(prefix="theo-world-") as dirname:
        folder = Path(dirname)
        source = folder / "test.json"
        source.write_text(json.dumps(make(), separators=(",", ":")), encoding="utf-8")
        look = folder / "look.json"
        cfg = dict(size=[320, 180], samples=4, bounces=0, seed=55, threads=o.jobs,
                   camera=dict(target=[0, 0, 1.1], fov=48))
        look.write_text(json.dumps(cfg), encoding="utf-8")
        for i in range(-o.warm, o.count):
            k = i % len(cases)
            seq = cases[k:] + cases[:k]
            if i % 2:
                seq = seq[::-1]
            for v, preview in seq:
                key = v + ("_preview" if preview else "_build")
                env["THEO_JOBS"] = str(jobs[v])
                tool = bins["old" if v == "old" else "new"]
                with tempfile.TemporaryDirectory(dir=folder) as root:
                    target = Path(root) / "asset"
                    command = [tool, "world", source, "--stats", "-o", target]
                    if preview:
                        command += ["--preview", "--look", look]
                    start = time.perf_counter_ns()
                    out = subprocess.check_output(command, env=env)
                    wall = time.perf_counter_ns() - start
                    run = json.loads(out)
                    assert run["ok"] and run["full"]["instances"] == 144
                    assert run["full"]["triangles"] == 144 * (48 * 4 + 20 * 24 * 8 * 2)
                    assert sha(target / "world.glb") == sha(target / "view.glb")
                    data = content(target / "world.glb")
                    if geometry is None:
                        geometry = data
                    assert geometry == data
                    cost = run["time_us"]
                    if preview:
                        h = sha(target / "world.png")
                        assert sha(target / "view.png") == h
                        if beauty is None:
                            beauty = h
                        assert beauty == h
                        if v != "old":
                            assert run["view"]["preview"]["reused_from"] == "world.png"
                            assert cost["preview_view"] == 0
                    if i >= 0:
                        row = dict(total_ns=wall, models_us=cost["models"],
                                   write_us=cost["write"], full_us=cost.get("preview_full", 0),
                                   view_us=cost.get("preview_view", 0))
                        order.append(key)
                        measurements.setdefault(key, []).append(row)
        print(json.dumps(dict(versions=versions, count=o.count, warmup=o.warm, jobs=jobs,
                              test_sha256=sha(source), look=cfg, instances=144,
                              triangles=run["full"]["triangles"], asset_equal_except_generator=True,
                              png_sha256=beauty, order=order, runs=measurements,
                              medians={k: describe(v) for k, v in measurements.items()}), indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", help="Theo 1.0 executable")
    parser.add_argument("new", help="Theo 1.1 executable")
    parser.add_argument("--jobs", default=32, type=int)
    parser.add_argument("--count", default=9, type=int)
    parser.add_argument("--warm", default=2, type=int)
    main(parser.parse_args())
