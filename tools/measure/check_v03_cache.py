"""Compare uncached and cached v3 edit sessions on the same generated GLBs."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
CAPACITY = 250000
EDITS = (
    "^54.5mm=>55mm",
    "^55mm=>54.75mm",
    "^11.5mm=>11.25mm",
    "^11.25mm=>11.5mm",
    "^8.3mm=>8.4mm",
    "^8.4mm=>8.3mm",
    "^54.75mm=>54.5mm",
)


def single_line(path):
    statements = []
    level = 0
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        if level:
            statements[-1] += " " + line
        else:
            statements.append(line)
        level += line.count("(") - line.count(")") + line.count("[") - line.count("]")
    if level:
        raise ValueError("unbalanced fixture")
    return ";".join(statements)


def session(exe, program, cache):
    flags = ["--cache-tris", str(CAPACITY)] if cache else []
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / "drive.glb"
        with subprocess.Popen([exe, "-i", "-o", target, *flags], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as proc:
            def invoke(request):
                proc.stdin.write(request.encode("utf-8") + b"\n")
                proc.stdin.flush()
                return json.loads(proc.stdout.readline())

            try:
                for s in (program, *EDITS):
                    start = time.perf_counter_ns()
                    n = invoke(s)
                    elapsed = (time.perf_counter_ns() - start) / 1e6
                    if not isinstance(n, int) or n <= 0:
                        raise ValueError((s, n))
                    stats = invoke("?cache") if cache else None
                    if cache and (stats["triangles"] > CAPACITY or stats["hits"] + stats["built"] != 194):
                        raise ValueError(stats)
                    rows.append(dict(ms=elapsed, triangles=n, cache=stats,
                                     sha256=hashlib.sha256(target.read_bytes()).hexdigest()))
            finally:
                proc.stdin.close()
            if proc.wait(timeout=30):
                raise ValueError("stream exited with an error")
    if len({r["sha256"] for r in rows}) < 5 or rows[0]["sha256"] != rows[-1]["sha256"]:
        raise ValueError("fixtures did not change and return to the original")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    exe = args.binary.resolve(strict=True)
    source = single_line(ROOT / "examples/getriebe.theo")
    checks = []
    reference = None
    for index in range(args.rounds):
        both = {}
        for use in ((False, True) if index % 2 == 0 else (True, False)):
            measures = session(exe, source, use)
            compare = [(r["triangles"], r["sha256"]) for r in measures]
            if reference is None:
                reference = compare
            elif reference != compare:
                raise ValueError(f"outputs changed in round {index} with cache {use}")
            both["cached" if use else "full"] = measures
        checks.append(both)

    def medians(key):
        return [statistics.median(c[key][i]["ms"] for c in checks) for i in range(len(EDITS) + 1)]

    full, cached = medians("full"), medians("cached")
    print(json.dumps(dict(program_sha256=hashlib.sha256(source.encode()).hexdigest(),
                          scope="Wall times from writing one UTF-8 request through receiving the reply. GLB validation and publication included. Cache query and digest excluded. Independent sessions, alternating order by round.",
                          edits=EDITS, rounds=args.rounds, max_cache_triangles=CAPACITY,
                          matching_files=len(checks) * len(full), differences=0,
                          full_median_ms=full, cached_median_ms=cached,
                          edit_speedup=sum(full[1:]) / sum(cached[1:]),
                          aggregate_speedup=sum(full) / sum(cached), trials=checks), indent=2))


if __name__ == "__main__":
    main()
