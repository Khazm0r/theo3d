"""Reproduce the watermill checks with Python's standard library.

The default mode only uses the CPU. Request --hardware to compare with
one Vulkan adapter. Use --full for the 960 x 540 reference pair.
"""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from read_png import error_rgb, read

ROOT = Path(__file__).resolve().parents[2]
SCENE = ROOT / "examples/world/brook.json"
LOOK = ROOT / "examples/world/brook-light.json"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def render(exe, folder, tag, settings, device):
    output = folder / tag
    light = folder / (tag + ".json")
    light.write_text(json.dumps(settings, allow_nan=False), encoding="utf-8")
    cmd = [
        exe,
        "world",
        SCENE,
        "--look",
        light,
        "--preview",
        "--device",
        device,
        "--stats",
        "-o",
        output,
    ]
    data = json.loads(subprocess.check_output(cmd, timeout=600))
    assert data["ok"]
    full = data["full"]
    assert full["instances"] == 1599
    assert full["triangles"] == 912580
    assert full["resources"]["stored_triangles"] == 63436
    image = full["preview"]
    backend = image.get("renderer", {"device": "cpu"})
    assert backend["device"] == device and image["samples"] == settings["samples"]
    if device == "gpu":
        assert backend["backend"] == "vulkan" and backend["ray_query"]
    assert data["view"]["preview"]["reused_from"] == "world.png"
    assert digest(output / "world.png") == digest(output / "view.png")
    glbs = {name: digest(output / (name + ".glb")) for name in ("library", "world", "view")}
    return read(output / "world.png"), glbs, backend


def run(args):
    tool = Path(shutil.which(args.theo) or args.theo).resolve(strict=True)
    info = json.loads(subprocess.check_output([tool, "info", "--check"]))
    assert info["check"]["flow"] and "stratified" in info["sampling"]
    result = dict(theo=info["theo"], scene=digest(SCENE), look=digest(LOOK))
    with tempfile.TemporaryDirectory(prefix="brook-") as directory:
        folder = Path(directory)
        look = json.loads(LOOK.read_bytes())
        small = dict(look, size=[192, 108], samples=8)
        first, glbs, _ = render(tool, folder, "first", small, "cpu")
        repeat, same, _ = render(tool, folder, "repeat", dict(small, threads=1), "cpu")
        assert same == glbs and repeat == first
        later, same, _ = render(tool, folder, "later", dict(small, time=1.5), "cpu")
        assert same == glbs and later != first
        result.update(repeat_identical=True, static_glbs=True, time_delta=error_rgb(first, later))
        if args.hardware:
            job = dict(look, size=[960, 540], samples=16) if args.full else small
            if args.full:
                first, same, _ = render(tool, folder, "reference", job, "cpu")
                assert same == glbs
            gpu, same, backend = render(tool, folder, "gpu", job, "gpu")
            assert same == glbs
            error = error_rgb(gpu, first)
            assert error["mae"] < 2, error
            result["pair"] = dict(
                size=job["size"], samples=job["samples"], adapter=backend["adapter"], rgb8=error
            )
    print(json.dumps(result, indent=2, allow_nan=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo")
    parser.add_argument("--hardware", action="store_true")
    parser.add_argument("--full", action="store_true")
    options = parser.parse_args()
    if options.full and not options.hardware:
        parser.error("--full needs --hardware")
    run(options)
