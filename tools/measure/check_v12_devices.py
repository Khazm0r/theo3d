"""Verify CLI previews on a real ray-query device, including saved manifests.

Use THEO_GPU to select one adapter when necessary. This script never changes
system graphics settings. The public examples are the only asset inputs.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess as sp
import tempfile

from read_png import read

ROOT = Path(__file__).resolve().parents[2]


def invoke(tool, *args):
    result = sp.run([tool, *args], cwd=ROOT, capture_output=True, timeout=300)
    if result.returncode:
        raise RuntimeError(result.returncode, result.stdout[-800:], result.stderr[-800:])
    return json.loads(result.stdout)


def reports(mode, manifest):
    if mode == "game":
        assert len(manifest["levels"]) == 3
        return {level["preview"]: level.get("renderer") for level in manifest["levels"]}
    if mode == "world":
        assert manifest["full"]["instances"] == 779
        views = (manifest["full"]["preview"], manifest["view"]["preview"])
        return {obj["file"]: obj.get("renderer") for obj in views}
    return {"preview.png": manifest.get("renderer")}


def check_image(path, report, requested, adapter):
    frame = read(path)
    assert frame.width > 0 and frame.height > 0 and min(frame.data) < max(frame.data)
    if requested == "cpu":
        assert report is None  # CPU directory manifests retain their 1.1 shape.
    else:
        assert report["requested"] == requested
        assert report["device"] == "gpu" and report["backend"] == "vulkan"
        assert report["adapter"] == adapter and report["ray_query"]
        assert report["primary_rays"] >= frame.width * frame.height
        assert report["dispatches"] > 0 and "fallback" not in report
    return [frame.width, frame.height]


def check_job(tool, adapter, mode, src, manifest, opts):
    reference = None
    sizes = None
    answers = {}
    with tempfile.TemporaryDirectory() as tmp:
        if "--look" in opts:
            opts = list(opts)
            idx = opts.index("--look") + 1
            look = json.loads((ROOT / opts[idx]).read_bytes())
            look.update(size=[384, 256] if mode == "game" else [320, 180], samples=4)
            small = Path(tmp) / "preview.json"
            small.write_text(json.dumps(look), encoding="utf-8")
            opts[idx] = small
        for device in ("cpu", "gpu", "auto"):
            out = Path(tmp) / device
            response = invoke(tool, mode, *src, "--device", device, "--preview", *opts, "-o", out)
            if mode == "generate":
                assert response["model"] == "model.json" and response["triangles"] > 0
            else:
                assert response["ok"]
            saved = json.loads((out / manifest).read_bytes())
            images = reports(mode, response)
            assert images == reports(mode, saved)
            dims = {file: check_image(out / file, meta, device, adapter) for file, meta in images.items()}
            assert dims
            models = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in out.glob("*.glb")}
            if mode == "generate":
                # A recipe produces editable model data instead of a GLB.
                models["model.json"] = hashlib.sha256((out / "model.json").read_bytes()).hexdigest()
            assert models
            if reference is None:
                reference, sizes = models, dims
            assert reference == models and sizes == dims
            answers[device] = len(images)
    return dict(previews=answers, dimensions=sizes, identical_models=sorted(reference))


def main(args):
    tool = Path(shutil.which(args.theo) or args.theo).resolve(strict=True)
    probe = invoke(tool, "info", "--devices", "--check")
    report = probe["check"]["renderer"]
    assert report["device"] == "gpu" and probe["check"]["matched_cpu_mask"]
    adapter = report["adapter"]
    jobs = (
        ("game", ["-f", "examples/handwagen.theo"], "asset.json",
         ["--look", "examples/looks/handwagen.json", "--lod", "5000,2000", "--distances", "8,25"]),
        ("world", ["examples/world/hamlet.json"], "world.json", ["--look", "examples/world/morning.json"]),
        ("generate", ["examples/generate/pine.json"], "generated.json", []),
    )
    results = {job[0]: check_job(tool, adapter, *job) for job in jobs}
    print(json.dumps(dict(theo=probe["theo"], adapter=adapter, results=results), indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo")
    main(parser.parse_args())
