"""Differential replay. Require exact old JSON, plans and all four unstyled formats."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import argparse
import hashlib
import json
from pathlib import Path
import tempfile

import check_v03_migration as old

ROOT = Path(__file__).resolve().parents[2]


def corpus():
    yield from old.corpus()
    for model in ("lochplatte.theo", "lochplatte.json", "halter.theo", "sechskant.theo",
                  "insel.theo", "kammer-offen.theo", "flansch-v3.theo", "getriebe.theo"):
        yield model, (ROOT / "examples" / model).read_text(encoding="utf-8")
    for case in json.loads((ROOT / "tools/measure/language.json").read_text(encoding="utf-8")):
        for form in ("short", "named", "graph"):
            data = case[form]
            source = data if isinstance(data, str) else json.dumps(data, separators=(",", ":"))
            yield f"{case['id']}-{form}", source
        if case.get("fault"):
            before, after, code = case["fault"]
            yield f"{case['id']}-fault-{code}", case["short"].replace(before, after, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--workers", type=int, default=16)
    args = parser.parse_args()
    binaries = [p.resolve(strict=True) for p in (args.old, args.new)]
    versions = [old.invoke(exe, "", ["--version"])[1].decode().strip().split()[1] for exe in binaries]
    if versions != ["0.3.0", "0.4.0"]:
        raise ValueError(versions)

    def verify(case):
        i, (name, code) = case
        fmt = ("glb", "gltf", "obj", "stl")[i % 4]
        with tempfile.TemporaryDirectory() as tmp:
            def build(which):
                path = Path(tmp) / f"model-{which}.{fmt}"
                exe = binaries[which]
                rc, response = old.invoke(exe, code, ["-s", "-o", path])
                if path.exists() != (rc == 0):
                    raise ValueError((name, "publication error", response))
                data = old.model(path.read_bytes(), fmt, versions[which]) if rc == 0 else None
                plan = old.invoke(exe, code, ["--plan"])
                return rc, response, data, plan

            a, b = build(0), build(1)
            if a != b:
                raise ValueError((name, fmt, "replay mismatch", a[0], b[0]))
            return ("export" if a[0] == 0 else "rejected", fmt,
                    "plan" if a[3][0] == 0 else "plan_rejected")

    cases = list(corpus())
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(verify, enumerate(cases)))
    text = json.dumps(cases, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    result = dict(versions=versions, cases=len(cases), corpus_sha256=hashlib.sha256(text).hexdigest(),
                  direct=dict(Counter(r[0] for r in results)), plans=dict(Counter(r[2] for r in results)),
                  exports=dict(Counter(r[1] for r in results if r[0] == "export")), mismatches=0)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
