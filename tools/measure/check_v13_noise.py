"""Compare sampling at a fixed ray budget on the public watermill.

All measurements use displayed RGB8 values with denoising disabled.
Neither of the longer reference renders is ground truth.
"""

import argparse
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_v13_render import LOOK, SCENE, digest, render

SEEDS = [3, 37, 61, 97, 137, 199]
METHODS = ("halton", "stratified")
REFERENCE = [("halton", 811), ("stratified", 991)]


def compare(rows, reference):
    """Sample variance over seeds and average squared error over all channels."""
    count = len(rows)
    size = len(reference)
    assert count > 1 and size and all(len(row) == size for row in rows)
    # Use integer sums before division to preserve nearly constant pixels.
    variance = 0
    for pixel in zip(*rows):
        variance += count * sum(c * c for c in pixel) - sum(pixel) ** 2

    def mse(row):
        return sum((c - y) ** 2 for c, y in zip(row, reference)) / size

    squared = list(map(mse, rows))
    return dict(
        sample_sd_rms=round(math.sqrt(variance / (count * (count - 1) * size)), 5),
        rmse=round(math.sqrt(sum(squared) / count), 5),
        rmse_by_seed=[round(math.sqrt(q), 5) for q in squared],
    )


def experiment(tool, folder, device):
    settings = dict(json.loads(LOOK.read_bytes()), size=[384, 216], denoise=False)
    info = json.loads(subprocess.check_output([tool, "info"]))
    assert "stratified" in info["sampling"]
    backend = set()
    worlds = set()

    def frame(sampling, seed, samples):
        tag = f"{sampling}-{seed}-{samples}"
        job = dict(settings, sampling=sampling, samples=samples, seed=seed)
        frame, meshes, details = render(tool, folder, tag, job, device)
        backend.add(details.get("adapter", "cpu"))
        worlds.add(meshes["world"])
        assert frame.srgb and frame.bpp == 4 and min(frame.data[3::4]) == 255
        return b"".join(frame.data[channel::4] for channel in range(3))

    a, b = [frame(method, seed, 256) for method, seed in REFERENCE]
    reference = [(x + y) / 2 for x, y in zip(a, b)]
    result = dict(
        theo=info["theo"],
        scene=digest(SCENE),
        look=digest(LOOK),
        size=settings["size"],
        paths=settings["indirect"]["paths"],
        bounces=settings["bounces"],
        denoise=settings["denoise"],
        units="sRGB channel values from 0 to 255",
        seeds=SEEDS,
        reference=dict(
            estimator="mean of two 256-sample images",
            sampling_and_seeds=REFERENCE,
            difference_rmse=round(
                math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)) / len(a)), 5
            ),
        ),
        trials=[],
    )
    for samples in (12, 32):
        for method in METHODS:
            rows = [frame(method, seed, samples) for seed in SEEDS]
            result["trials"].append(
                dict(samples=samples, sampling=method, **compare(rows, reference))
            )
    assert len(backend) == len(worlds) == 1
    result.update(device=device, adapter=backend.pop(), world=worlds.pop())
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo")
    parser.add_argument("--device", choices=["cpu", "gpu"], default="cpu")
    args = parser.parse_args()
    tool = Path(shutil.which(args.theo) or args.theo).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="mill-noise-") as directory:
        print(
            json.dumps(
                experiment(tool, Path(directory), args.device),
                indent=2,
                allow_nan=False,
            )
        )
