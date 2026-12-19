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
    from check_v04_migration import corpus as existing
    yield from existing()
    yield "himmelsuhr", (ROOT / "examples/himmelsuhr.theo").read_text(encoding="utf-8")
    yield "cogs", "c1 1 96!96@x3"
    yield "spheres", "v3;row(s(.5,24,12),40,x(2))"
    yield "locomotive", (ROOT / "examples/agent/werkstatt.theo").read_text(encoding="utf-8")
    yield "rack", "v3;row(c(.5,3,48),16,x(2))"
    yield "precision", "v3;q=c(.4,1,80);[q@x(0),q@x(1e7),q@x(4),q@x(6),q@x(2e7),q@x(10),q@x(12)]"
    yield "invalid", "v3;q=c(.4,1,80);[q@x(0),q@x(1e20),q@x(4),q@x(6),q@x(1e25),q@x(10),q@x(12)]"


def compare_images(bins, versions):
    # The historical comparison is fixed at four inputs and eight outputs.
    # Newer JSON profile examples have no matching legacy compact program.
    styles = [(name, ROOT / "examples" / (name + ".theo"),
               ROOT / "examples/looks" / (name + ".json"))
              for name in ("getriebe", "handwagen", "himmelsuhr")]
    styles.append(("lok", ROOT / "examples/agent/werkstatt.theo", ROOT / "examples/agent/lok.look.json"))
    checks = []
    with tempfile.TemporaryDirectory() as tmp:
        for name, program, look in styles:
            code = program.read_text(encoding="utf-8")
            for mode in ("glb","gltf","beauty","albedo","normal","depth","mask","id"):
                fmt = mode if mode in ("glb","gltf") else "png"
                def output(i):
                    dest = Path(tmp) / f"{name}-{mode}-{i}.{fmt}"
                    args = ["-o", dest, "--look", look, "--size", "256x192", "-s"]
                    if fmt == "png":
                        args += ["--threads", "4", "--samples", "2", "--pass", mode]
                    result, response = old.invoke(bins[i], code, args)
                    assert result == 0, (name, mode, response)
                    data = dest.read_bytes()
                    if fmt != "png":
                        data = old.model(data, fmt, versions[i])
                    return data, response
                a, b = output(0), output(1)
                if a != b:
                    raise ValueError((name,mode,"styled mismatch",a[0]==b[0],a[1]==b[1]))
                checks.append(dict(model=name,mode=mode,sha256=hashlib.sha256(a[0]).hexdigest()))
    return checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--workers", type=int, default=16)
    parser.add_argument("--versions", nargs=2, default=["0.4.0", "0.5.0"])
    args = parser.parse_args()
    binaries = [p.resolve(strict=True) for p in (args.old, args.new)]
    versions = [old.invoke(exe, "", ["--version"])[1].decode().strip().split()[1] for exe in binaries]
    if versions != args.versions:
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

    styles = compare_images(binaries, versions)
    cases = list(corpus())
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(verify, enumerate(cases)))
    text = json.dumps(cases, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    result = dict(versions=versions, cases=len(cases), corpus_sha256=hashlib.sha256(text).hexdigest(),
                  direct=dict(Counter(r[0] for r in results)), plans=dict(Counter(r[2] for r in results)),
                  exports=dict(Counter(r[1] for r in results if r[0] == "export")), mismatches=0, styles=styles)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
