"""Run explicitly selected CPU and Vulkan paths, including startup and PNG.

This is an optional hardware check. Each process receives the same inputs,
with the device flag as the only settings change. No application server,
engine session or graphics window is required. Run on an idle machine.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess as sp
import tempfile
import time

from read_png import error_rgb, read

ROOT = Path(__file__).resolve().parents[2]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def summary(values):
    median = statistics.median(values)
    return dict(median_s=median, min_s=min(values), max_s=max(values),
                mad_s=statistics.median(abs(t - median) for t in values))


def run(args):
    tool = Path(shutil.which(args.theo) or args.theo).resolve(strict=True)
    env = dict(os.environ, THEO_JOBS=str(args.jobs))
    probe = json.loads(sp.check_output([tool, "info", "--devices", "--check"], env=env))
    if not probe["check"]["matched_cpu_mask"] or probe["check"]["renderer"]["device"] != "gpu":
        raise RuntimeError(probe["check"]["renderer"])
    cases = [
        ("probe", None, None, [96, 96], 4),
        ("lantern", "tide-lantern.json", "looks/tide-lantern-dusk.json", [528, 640], 16),
        ("hamlet", "world/hamlet.json", "world/morning.json", [1152, 648], 16)
    ]
    doc = dict(theo=probe["theo"], adapter=probe["check"]["renderer"]["adapter"],
               count=args.count, jobs=args.jobs, warmups=1,
               method="Fresh process to exit, including input, construction, render, PNG and any GLB writes. Alternating order.",
               comparison="RGB8 absolute error vs CPU, alpha excluded. Each final pair at the stated native resolution.",
               cases={})
    for key, model, style, size, samples in cases:
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            inputs = []
            job = {}
            if style:
                f = ROOT / "examples" / style
                inputs.append(digest(f))
                job = json.loads(f.read_bytes())
            job.update(size=size, samples=samples, threads=args.jobs)
            path = home / "look.json"
            path.write_text(json.dumps(job, separators=(",", ":")), encoding="utf-8")
            if model:
                source = ROOT / "examples" / model
                inputs.append(digest(source))
            runs = []
            images = {}
            for i in range(-1, args.count):
                order = ["cpu", "gpu"]
                if i % 2:
                    order.reverse()
                for device in order:
                    target = home / (device + str(i))
                    if key == "hamlet":
                        cmd = ["world", source, "--preview", "-o", target]
                        image = target / "world.png"
                    else:
                        image = target.with_suffix(".png")
                        cmd = (["-f", source] if model else ["b"]) + ["-o", image]
                    cmd = [tool, *cmd, "--stats", "--look", path, "--device", device]
                    start = time.perf_counter_ns()
                    out = sp.run(cmd, capture_output=True, timeout=600, env=env)
                    wall = (time.perf_counter_ns() - start) / 1e9
                    if out.returncode:
                        raise RuntimeError(out.stdout[-600:], out.stderr[-600:])
                    data = json.loads(out.stdout)
                    report = data["full"]["preview"] if key == "hamlet" else data["image"]
                    backend = report.get("renderer", {"device": "cpu"})
                    if backend["device"] != device or report["samples"] != samples:
                        raise RuntimeError(report)
                    if device == "gpu":
                        assert backend["ray_query"] and backend["adapter"] == doc["adapter"]
                        assert backend["primary_rays"] == size[0] * size[1] * samples
                    if key == "hamlet":
                        assert data["full"]["triangles"] == 890400
                        if device == "gpu":
                            assert backend["stored_triangles"] == 45472
                    images[device] = image
                    runs.append(dict(iteration=i, device=device, wall_s=wall,
                                     sha256=digest(image), size_bytes=image.stat().st_size))
                    print(key, i, device, round(wall, 4), flush=True)
            result = dict(size=size, samples=samples, inputs=inputs, runs=runs)
            for device in ("cpu", "gpu"):
                chosen = [r for r in runs if r["device"] == device and r["iteration"] >= 0]
                result[device] = summary([r["wall_s"] for r in chosen])
                result[device]["unique_png"] = len({r["sha256"] for r in chosen})
            result["speed_ratio"] = result["cpu"]["median_s"] / result["gpu"]["median_s"]
            result["error"] = error_rgb(read(images["gpu"]), read(images["cpu"]))
            doc["cases"][key] = result
            print(key, result["error"], flush=True)
    args.output.write_text(json.dumps(doc, indent=2, allow_nan=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo")
    parser.add_argument("output", type=Path)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--jobs", type=int, default=28)
    options = parser.parse_args()
    if options.output.exists() or options.count < 1 or not 1 <= options.jobs <= 32:
        parser.error("Use a new output file, a positive repeat count and 1..32 workers")
    run(options)
