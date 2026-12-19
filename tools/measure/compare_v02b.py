"""Compare two local 0.2b CLI builds. Matching rejections are not successes."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import random
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PAIRS = [
    "b2;s1.2 16 8", "s1 16 8;s1 16 8@x1", "b2;c.5 4", "c1 2;c.5 3", "s;s@x.7", "i;i@x.75",
    "b2;s.6@z1", "b2;b2rx17ry33", "b2;b2r30@.1 .2 .3", "b2;b1 1 4r30",
    "c1 2;c.5 4rx90", "p;c.5 4rx90", "b2;b2@x2.0000000000000004",
    "b2;b2@x1.9999999999999998", "c1 2;c1 2@x1", "c1 2;c1 2@x2", "i1 1;b2", "s1 16 8;b2",
    "s;s@x2", "b2;s1 16 8@x2", "b2;k.5 4", "t;c.3 4rx90", "b2;c.5 4ry30", "b2;c.5 4rz45",
    "p;c1 3", "c1 2;c1 2@z1", "c1 2;c1 2@z2", "b2;b1 1 4@x.5", "b2;b1 1 4@x.49999999999999994",
    "i1.2 2;b2", "s1.2 32 16;b2", "t;t@x1", "b2;t", "b2;i1 1@x.5", "b2;b2r45",
]


def requests():
    for pair in PAIRS:
        for op in "+&-":
            yield (f"{pair};{op}",)
    for count in (3, 5, 7, 9, 12, 16, 24, 32, 36, 48, 64, 96, 128):
        for op in "+&-":
            yield (f"b2;c.5 4 {count};{op}",)
    rng = random.Random(926478)
    first = ("b2", "p1 .5 2 11", "i1 0", "t.75 .25 10 5", "s1 8 4", "c.9 2 10",
             "b2%0 1 .25", "b2/0 1/0 8")
    second = ("b2", "i1 0", "c.85 1.4 9", "k.7 2 .3 9", "s.85 7 4")
    for _ in range(128):
        rot = " ".join(f"{rng.uniform(-180, 180):.3f}" for _ in range(3))
        pos = " ".join(f"{rng.uniform(-1, 1):.3f}" for _ in range(3))
        pair = f"{rng.choice(first)};{rng.choice(second)}r{rot}@{pos}"
        for op in "+&-":
            yield (f"{pair};{op}",)
    for path in sorted((ROOT / "examples").iterdir()):
        if path.suffix in (".theo", ".json"):
            yield ("-f", str(path))


def run(binary, request, path):
    proc = subprocess.run([binary, *request, "-s", "-o", path], capture_output=True, timeout=60)
    if proc.stderr or proc.returncode not in (0, 2) or (proc.returncode == 0) != path.exists():
        raise RuntimeError((request, proc))
    return (proc.returncode, proc.stdout,
            hashlib.sha256(path.read_bytes()).digest() if path.exists() else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--workers", type=int, default=16)
    args = parser.parse_args()
    binaries = (args.before.resolve(strict=True), args.after.resolve(strict=True))

    def compare(item):
        i, request = item
        fmt = ("glb", "gltf", "obj", "stl")[i % 4]
        with tempfile.TemporaryDirectory() as tmp:
            a, b = [run(exe, request, Path(tmp) / f"model-{j}.{fmt}")
                    for j, exe in enumerate(binaries)]
        if a != b:
            raise ValueError(f"Different result at index {i}: {request} ({fmt})")
        return a[0]

    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(compare, enumerate(requests())))
    print(json.dumps(dict(comparisons=len(results), success=results.count(0),
                          rejections=results.count(2), differences=0)))


if __name__ == "__main__":
    main()
