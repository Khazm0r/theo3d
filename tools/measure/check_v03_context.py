"""Cross-check embedded context costs against the actual UTF-8 files on disk.

Usage: python tools/measure/check_v03_context.py MEASURE THEO CONTEXT_JSON
The optional measurement binary embeds data at compile time. Build it before
counting. A previous report or a stale measurement binary must not pass.
"""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
FILES = {
    "skill": "skills/theo/SKILL.md",
    "language": "skills/theo/references/sprache.md",
    "protocol": "skills/theo/references/protokoll.md",
    "wagon_with_comments": "examples/handwagen.theo",
    "wagon_short_file": "examples/handwagen-kurz.theo",
}
EXTRA = {
    "guide_v3": "skills/theo/references/v3.md",
    "drive_with_comments": "examples/getriebe.theo",
    "plate_with_comments": "examples/lochplatte.theo",
    "plate_plan_file": "examples/lochplatte.json",
}


def run(args, data=None):
    return subprocess.run(args, input=data, capture_output=True, timeout=60, check=True).stdout


def check(measure, theo, report):
    def count(data):
        result = json.loads(run([measure, "count"], data))
        if result["bytes"] != len(data):
            raise ValueError(f"byte count mismatch: {len(data)} vs {result}")
        return result

    current = json.loads(run([measure, "context", theo]))
    files = {}
    for key, path in {**FILES, **EXTRA}.items():
        value = count((ROOT / path).read_bytes())
        if key in FILES:
            if current.get(key) != value:
                raise ValueError(f"stale measurement executable: rebuild for {path}")
            if report.get(key) != value:
                raise ValueError(f"stale context report: regenerate for {path}")
        files[path] = value
    if current != report:
        raise ValueError("context report differs from the current CLI response measurements")
    commands = {f"spec {name}": count(run([theo, "spec", *name.split()]))
                for name in ("v3", "fn", "v3 fn", "plan", "chamfer")}
    return dict(encoding="o200k_base", scope="Actual file bytes and CLI replies including LF.",
                verified_context=True, files=files, commands=commands)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("measure", type=Path)
    parser.add_argument("theo", type=Path)
    parser.add_argument("context", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.measure.resolve(strict=True), args.theo.resolve(strict=True),
                           json.loads(args.context.read_bytes())), indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
