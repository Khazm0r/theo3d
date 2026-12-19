"""Process-level PNG measurements. Run without other benchmarks or renders."""
import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
from statistics import median
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", type=Path)
    parser.add_argument("theo", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    tool, binary = args.sample.resolve(strict=True), args.theo.resolve(strict=True)
    counts = [1, 4, 8, 16, 24, 32]
    groups = [
        ("start", ["--version"], [None], 15, 0),
        ("sphere-model", ["s1 64 32", "-m", "t"], [None], 9, 0),
        ("sphere-mask", ["s1 64 32", "--size", "384x256", "--samples", "8", "--pass", "mask"],
         counts, 5, 384 * 256 * 8),
        ("sphere-studio", ["s1 64 32", "--size", "384x256", "--samples", "8", "--paint", "brass"],
         counts, 5, 384 * 256 * 8),
        ("sphere-path", ["s1 64 32", "--size", "384x256", "--samples", "8", "--paint", "brass",
                         "--bounces", "2"], counts, 5, 384 * 256 * 8),
        ("clock-mask", ["-f", "examples/himmelsuhr.theo", "--size", "640x600", "--pass", "mask",
                        "--samples", "4"], [32], 5, 640 * 600 * 4),
        ("clock-preview", ["-f", "examples/himmelsuhr.theo", "--size", "640x600", "--samples", "4",
                           "--look", "examples/looks/himmelsuhr.json", "--bounces", "0"], [32], 5, 640 * 600 * 4),
        ("clock-path", ["-f", "examples/himmelsuhr.theo", "--size", "640x600", "--samples", "4",
                        "--look", "examples/looks/himmelsuhr.json"], [32], 5, 640 * 600 * 4),
    ]
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / "frame.png"
        for name, options, threads, runs, count in groups:
            samples = {n: [] for n in threads}
            digest = None
            for i in range(-1, runs):
                for n in (threads if i % 2 == 0 else threads[::-1]):
                    cmd = [tool, binary, *options]
                    if n:
                        cmd.extend(["--threads", str(n), "-o", target])
                    reply = subprocess.check_output(cmd, cwd=ROOT, timeout=180, text=True)
                    micros, peak_bytes = map(int, reply.split())
                    assert peak_bytes and micros
                    if n:
                        sha = hashlib.sha256(target.read_bytes()).hexdigest()
                        assert digest in (None, sha), (name, n, sha, digest)
                        digest = sha
                    if i >= 0:
                        samples[n].append([micros, peak_bytes])
            rows = []
            for n in threads:
                us = median(v[0] for v in samples[n])
                speedup = median(v[0] for v in samples[threads[0]]) / us
                row = dict(threads=n, median_us=us, median_peak_bytes=median(v[1] for v in samples[n]),
                           times_first=round(speedup, 3), primary_million_per_sec=round(count / us, 4),
                           samples_us_bytes=samples[n])
                rows.append(row)
                print(name, n, us, row["median_peak_bytes"], row["times_first"], flush=True)
            results.append(dict(name=name, args=options, sha256=digest, primary_rays=count, rows=rows))
    data = dict(version=subprocess.check_output([binary, "--version"], text=True).strip(),
                os=platform.system(), cpu=platform.machine(), logical_cpus=os.cpu_count(),
                method="Separate CLI including launch, validation, PNG encoding and publication when rendered. "
                       "Discard first run per case and thread count. Alternate ascending and descending order. "
                       "PeakWorkingSetSize on Windows; digests checked on every repetition.",
                results=results)
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
