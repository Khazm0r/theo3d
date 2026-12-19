"""Black-box boundary tests for the native renderer. Python stdlib only.

Use an optional theo-sample Windows helper for process timing and peak memory.
Run with no competing measurements when comparing timings.
"""
import argparse
import hashlib
import json
from math import cos, pi
from pathlib import Path
import subprocess
import tempfile

from read_png import read


def check(exe, sample, root):
    images = []
    out = root / "frame.png"
    bad = []

    def frame(name, args, expected):
        command = [exe, *args, "-o", out]
        if sample:
            command.insert(0, sample)
        proc = subprocess.run(command, cwd=root, capture_output=True, check=True, timeout=300)
        assert not proc.stderr, proc.stderr
        raw = out.read_bytes()
        img = read(out)
        assert (img.width, img.height, img.bits, img.kind) == expected
        row = dict(name=name, args=args, sha256=hashlib.sha256(raw).hexdigest(), bytes=len(raw))
        if sample:
            row["time_us"], row["peak_bytes"] = map(int, proc.stdout.split())
            assert row["time_us"] > 0 and row["peak_bytes"] > 0
        else:
            assert json.loads(proc.stdout)["ok"] is True
        images.append(row)
        return img

    # Put every centre strictly inside the square. No assumptions about how
    # precisely equal exterior boundary locations are handled.
    img = frame("maximum-area", ["b2", "-v", "top:mask:4096:1", "--height", "2"],
                (4096, 4096, 8, 0))
    assert img.data == b"\xff" * (4096 ** 2)
    del img
    # The long axis is exactly 8192 m wide. A two metre block spans the
    # middle two pixels. One scanline also exercises the worker limit.
    img = frame("maximum-side", ["b2", "-v", "top:id:8192x1:512", "--height", "1",
                                "--threads", "64"], (8192, 1, 16, 0))
    assert img.data == b"\0\0" * 4095 + b"\0\1" * 2 + b"\0\0" * 4095
    # 1000 columns, 501 latitude intervals. The equator runs halfway between
    # the two largest rings. Test the polygon's inradius and circumradius.
    sphere = "s1 1000 501"
    img = frame("million-mask", [sphere, "-v", "top:mask:256:1", "--height", "4"],
                (256, 256, 8, 0))
    outer = cos(pi / 1002)
    inner = outer * cos(pi / 1000)
    hits = 0
    for i, pixel in enumerate(img.data):
        y, x = divmod(i, 256)
        r2 = ((x - 127.5) ** 2 + (y - 127.5) ** 2) / 4096
        assert r2 < inner**2 or r2 > outer**2
        assert pixel == (255 if r2 < inner**2 else 0), (i, pixel, r2)
        hits += pixel == 255
    assert 12000 < hits < 14000
    expected_alpha = img.data
    img = frame("million-lit", [sphere, "-v", "top:beauty:256:1", "--height", "4",
                                "--transparent", "-p", "copper", "--bounces", "2"],
                (256, 256, 8, 6))
    assert img.srgb and img.data[3::4] == expected_alpha
    assert len(set(img.data[::4])) > 80

    previous = out.read_bytes()
    for args, resource, maximum in [
        (["s1 1000 502"], "triangles", 1000000),
        (["b", "--size", "8193x1"], "image side", 8192),
        (["b", "--size", "4097x4096"], "pixels", 16777216),
        (["b", "-v", "top:mask:4096:17"], "primary rays", 268435456),
        (["b", "-v", "top:beauty:4096x2049:2", "--denoise"], "denoised pixels", 8388608),
        (["b", "-v", "top:beauty:2048:28", "--bounces", "6"], "ray queries", 3221225472),
    ]:
        proc = subprocess.run([exe, *args, "-o", out], cwd=root, capture_output=True, timeout=60)
        result = json.loads(proc.stdout)
        assert proc.returncode == 2 and not proc.stderr
        assert (result["err"], result["resource"], result["max"]) == ("limit", resource, maximum)
        assert out.read_bytes() == previous and not list(root.glob(".theo-*"))
        bad.append(dict(args=args, diagnostic=result))
    return dict(images=images, sphere_hits=hits, rejected=bad, preserved=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--sample", type=Path)
    args = parser.parse_args()
    exe = args.theo.resolve(strict=True)
    sample = args.sample.resolve(strict=True) if args.sample else None
    with tempfile.TemporaryDirectory() as tmp:
        result = check(exe, sample, Path(tmp))
    result.update(version=subprocess.check_output([exe, "--version"], text=True).strip(),
                  method="One CLI invocation per case. Optional Windows peak working set and wall time.")
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(len(result["images"]), "valid,", len(result["rejected"]), "rejected,",
          result["sphere_hits"], "sphere pixels")


if __name__ == "__main__":
    main()
