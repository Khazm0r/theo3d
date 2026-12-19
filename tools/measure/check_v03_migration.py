"""Cross-version acceptance. Supply the actual 0.2b and 0.3 executables."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile

import compare_v02b

ROOT = Path(__file__).resolve().parents[2]
OLD_FILES = """balken.json bohrung.theo fase.theo flansch.theo handwagen-kurz.theo
handwagen.theo kammer.json rad.theo reparatur.json schnittmenge.theo teilung.theo
tetraeder.json tunnel.theo vereinigung.theo""".split()
RAW = {"reparatur.json", "tetraeder.json"}


def corpus():
    for index, request in enumerate(compare_v02b.requests()):
        if len(request) == 1:
            yield f"pair-{index:03d}", request[0]
    for name in OLD_FILES:
        yield name, (ROOT / "examples" / name).read_text(encoding="utf-8")
    for group in ("cases", "variants", "wagon"):
        for entry in json.loads((ROOT / "tools/measure" / f"{group}.json").read_text(encoding="utf-8")):
            yield f"{group}-{entry['id']}", entry["theo"]
    for i, example in enumerate((
        "mm;p=b20 30 40%0 1 4;bar:$p@x35r15!3", "b2/0 1/0 8*2rx10@x4",
        "mm;b20;b20@x10;-%0 1 1", "c.5 2 12ry30rx45!3@z4", "cm;b2~xz",
        "a=i1 1;hub:$a@x2ry15;spoke:$a@x4*2!6",
    )):
        yield f"edit-{i}", example


def model(data, fmt, version):
    # Compare every output byte except the literal generator version, JSON
    # chunk padding and the two GLB lengths necessarily changed by it.
    if fmt in ("obj", "stl"):
        return data
    rest = b""
    if fmt == "glb":
        magic, spec, length, size, kind = struct.unpack_from("<4sIII4s", data)
        if (magic, spec, length, kind) != (b"glTF", 2, len(data), b"JSON") or size % 4:
            raise ValueError("invalid GLB header")
        rest = data[20 + size:]
        data = data[20:20 + size].rstrip(b" ")
    expected = ("Theo " + version).encode()
    if json.loads(data)["asset"]["generator"].encode() != expected or data.count(expected) != 1:
        raise ValueError("unexpected generator")
    return data.replace(expected, b"Theo *") + rest


def invoke(exe, code, args):
    p = subprocess.run([exe, *args], input=code.encode("utf-8"), capture_output=True, timeout=90)
    if p.stderr or p.returncode not in (0, 2):
        raise RuntimeError((exe, args, p))
    return p.returncode, p.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--workers", type=int, default=16)
    args = parser.parse_args()
    binaries = [p.resolve(strict=True) for p in (args.old, args.new)]
    versions = [invoke(exe, "", ["--version"])[1].decode().strip().split()[1] for exe in binaries]
    if versions != ["0.2.0-alpha.2", "0.3.0"]:
        raise ValueError(versions)

    def verify(case):
        i, (name, code) = case
        fmt = ("glb", "gltf", "obj", "stl")[i % 4]
        with tempfile.TemporaryDirectory() as tmp:
            def build(which, script, label):
                path = Path(tmp) / f"{label}.{fmt}"
                rc, response = invoke(binaries[which], script, ["-s", "-o", path])
                if path.exists() != (rc == 0):
                    raise ValueError((name, "publication error", response))
                data = model(path.read_bytes(), fmt, versions[which]) if rc == 0 else None
                return rc, response, data

            before = build(0, code, "before")
            after = build(1, code, "after")
            if before != after:
                raise ValueError((name, code, fmt, "direct", before[:2], after[:2]))
            if not code.lstrip().startswith("{"):
                if build(1, "v1;" + code, "tagged") != before:
                    raise ValueError((name, "explicit v1"))
            rc, graph = invoke(binaries[1], code, ["--plan"])
            if name in RAW:
                if rc != 2 or json.loads(graph).get("err") != "raw_plan":
                    raise ValueError((name, "expected raw_plan"))
                return "raw_v1", fmt
            if rc != 0:
                raise ValueError((name, code, "migration", graph))
            text = graph.decode("utf-8")
            if json.loads(text)["v"] != 3 or invoke(binaries[1], text, ["--plan"]) != (0, graph):
                raise ValueError((name, "unstable plan"))
            migrated = build(1, text, "replay")
            if before[0] == 0:
                if migrated != before:
                    raise ValueError((name, code, "replay", before[:2], migrated[:2]))
                return "export", fmt
            if migrated[0] != 2 or json.loads(before[1])["err"] != json.loads(migrated[1])["err"]:
                raise ValueError((name, "changed rejection", before[:2], migrated[:2]))
            return "rejected", fmt

    cases = list(corpus())
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(verify, enumerate(cases)))
    counts = Counter(k for k, _ in results)
    print(json.dumps({
        "versions": versions, "executables_sha256": [hashlib.sha256(p.read_bytes()).hexdigest() for p in binaries],
        "cases": len(cases), "tagged_compact": sum(not code.lstrip().startswith("{") for _, code in cases),
        "direct_exports": counts["export"] + counts["raw_v1"], "direct_differences": 0,
        "roundtrip_exports": counts["export"], "roundtrip_differences": 0,
        "matched_rejections": counts["rejected"], "raw_stay_v1": counts["raw_v1"],
        "successful_formats": Counter(fmt for kind, fmt in results if kind != "rejected"),
        "generator_version_excluded": True, "workers": args.workers
    }, indent=2))


if __name__ == "__main__":
    main()
