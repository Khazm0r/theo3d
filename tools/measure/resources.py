"""CLI time and peak resident bytes, separate from the CPU microbenchmarks."""
import argparse
import json
import os
import platform
import statistics
import subprocess
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", type=Path)
    parser.add_argument("theo", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    tool, binary = args.sample.resolve(), args.theo.resolve()
    cases = [
        ("reference", "b2"),
        ("union", "b2;b2@x1;+"),
        ("cavity", "b2;b;-"),
        ("tunnel", "b2;b1 1 4;-"),
        ("intersection_45", "b2;b2r45;&"),
        ("bore_32", "b2;c.5 4;-"),
        ("bevel", "b2%0 1 .25"),
        ("bore_128", "b2;c.5 4 128;-"),
        ("spheres", "s;s@x1;&"),
    ]
    rows = []
    for name, program in cases:
        command = [binary, program, "-m", "v"]
        volume = json.loads(subprocess.check_output(command))
        assert volume > 0
        samples = []
        for i in range(14):
            reply = subprocess.check_output([tool, *command], text=True)
            micros, peak_bytes = map(int, reply.split())
            if not peak_bytes:
                raise RuntimeError("Platform did not return peak RSS")
            if i >= 3:
                samples.append([micros, peak_bytes])
        rows.append(dict(case=name, program=program, volume=volume, samples=samples,
                         median_us=statistics.median(s[0] for s in samples),
                         median_peak_bytes=statistics.median(s[1] for s in samples)))
    info = dict(version=subprocess.check_output([binary, "--version"], text=True).strip(),
                os=platform.system(), machine=platform.machine(), logical_cpus=os.cpu_count(),
                method="theo-sample with wait4. One CLI process with -m v, no export, "
                       "stdout discarded. 3 warm-ups then 11 [wall us, peak resident bytes] "
                       "per case. Windows reports PeakWorkingSetSize. Includes process startup.",
                cases=rows)
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
