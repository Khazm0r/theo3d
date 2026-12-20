"""Count and execute the two input programs for each fixed GLB task.

Run only on this repository's reviewed, local test fixtures. Each Blender
program is Python code. Nothing is downloaded or submitted to a model.
A paired row is reported only after the actual exports have passed the
independent re-import and geometry checks in theo-measure.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess as sp
import tempfile
import time

HERE = Path(__file__).resolve().parent
SIDES = ("theo", "blender")
HEADER = "import bpy\nbpy.ops.wm.read_factory_settings(use_empty=True)\n"
FOOTER = ("\nbpy.ops.export_scene.gltf(filepath='x.glb',export_texcoords=False,"
          "export_normals=False,export_materials='NONE',export_apply=True)")


def compact(data):
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def which(name):
    return Path(shutil.which(name) or name).resolve(strict=True)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(argv, **kwargs):
    result = sp.run(argv, capture_output=True, timeout=300, **kwargs)
    if result.returncode:
        raise RuntimeError(argv[0], result.returncode, result.stdout[-800:], result.stderr[-800:])
    return result


def inputs():
    rows = []
    hashes = {}
    for family in ("cases", "variants", "wagon"):
        payload = (HERE / (family + ".json")).read_bytes()
        hashes[family] = sha(payload)
        for obj in json.loads(payload):
            name = obj["id"]
            if not name.isalnum() or not name.isascii():
                raise ValueError(name)
            task = "Export x.glb. " + obj["task"]
            row = dict(id=name, group=family, task=task)
            for side in SIDES:
                body = obj[side]
                if side == "theo":
                    argv = [side, body, "-o", "x.glb"]
                else:
                    argv = [side, "-b", "--factory-startup", "--disable-autoexec",
                            "--python-exit-code", "1", "--python-expr", HEADER + body + FOOTER]
                row[side] = dict(program=body, argv=argv)
            rows.append(row)
    if len(set(r["id"] for r in rows)) != len(rows) or len(rows) != 25:
        raise ValueError("unexpected fixture set")
    return rows, hashes


def pair(row, side, exe, root):
    key = row["id"] + "-" + side
    spec = row[side]
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        folder = Path(tmp)
        env = os.environ.copy()
        for name in ("CONFIG", "EXTENSIONS", "SCRIPTS", "DATAFILES"):
            env["BLENDER_USER_" + name] = str(folder / name.lower())
        start = time.perf_counter_ns()
        result = run([exe, *spec["argv"][1:]], cwd=folder, env=env)
        elapsed = (time.perf_counter_ns() - start) / 1e9
        data = (folder / "x.glb").read_bytes()
        if data[:4] != b"glTF" or len(data) != int.from_bytes(data[8:12], "little"):
            raise ValueError(key)
        (root / (key + ".glb")).write_bytes(data)
        spec.update(sha256=sha(data), size=len(data), process_s=elapsed)
        # Exact UTF-8 logs are diagnostic only. They are never added to
        # a normalized tool exchange or assumed to be read by a model.
        spec["logs"] = [s.decode("utf-8", errors="replace") for s in (result.stdout, result.stderr)]
        print(key, len(data), f"{elapsed:.4f} s", flush=True)


def count(rows, counter):
    queue = []
    values = []
    for row in rows:
        for side in SIDES:
            spec = row[side]
            body = spec["program"]
            fields = {
                "task": row["task"],
                "program": body,
                "payload": compact({"source": body}),
                "command": compact({"argv": spec["argv"]}),
                "reply": compact({"ok": True, "file": "x.glb"}),
                "stdout": spec["logs"][0],
                "stderr": spec["logs"][1],
            }
            del spec["logs"]
            spec["tokens"] = {}
            for key, text in fields.items():
                queue.append((spec["tokens"], key))
                values.append(text)
    sizes = json.loads(run([counter, "count-batch"], input=compact(values).encode()).stdout)
    for (tokens, key), text, result in zip(queue, values, sizes, strict=True):
        if result["bytes"] != len(text.encode("utf-8")):
            raise ValueError("UTF-8 byte mismatch")
        tokens[key] = result["tokens"]
    for row in rows:
        for side in SIDES:
            t = row[side]["tokens"]
            t["shared"] = t["task"] + t["payload"] + t["reply"]
            t["shell"] = t["task"] + t["command"] + t["reply"]


def summarize(rows):
    result = {"tasks": len(rows)}
    for side in SIDES:
        fields = rows[0][side]["tokens"]
        result[side] = {key: sum(r[side]["tokens"][key] for r in rows) for key in fields}
    for key in ("program", "shared", "shell"):
        savings = [1 - row["theo"]["tokens"][key] / row["blender"]["tokens"][key] for row in rows]
        result[key] = dict(
            share_saved=1 - result["theo"][key] / result["blender"][key],
            median_share_saved=statistics.median(savings),
            fewer=sum(v > 0 for v in savings),
            tied=sum(v == 0 for v in savings),
            more=sum(v < 0 for v in savings),
        )
    return result


def main(args):
    dst = Path(args.out).resolve()
    if dst.exists():
        raise FileExistsError(dst)
    counter = which(args.counter)
    apps = {name: which(name) for name in SIDES}
    versions = {k: run([exe, "--version"]).stdout.decode().splitlines()[0] for k, exe in apps.items()}
    rows, hashes = inputs()
    dst.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=dst.parent) as tmp:
        root = Path(tmp)
        for i, row in enumerate(rows):
            for side in (SIDES if i % 2 == 0 else SIDES[::-1]):
                pair(row, side, apps[side], root)
        verified = json.loads(run([counter, "compare", root, *(r["id"] for r in rows)]).stdout)
        for row in rows:
            row["geometry"] = verified["checks"][row["id"]]
            if not row["geometry"]["ok"]:
                raise ValueError(row["id"])
    count(rows, counter)
    groups = {k: summarize([r for r in rows if r["group"] == k]) for k in hashes}
    dest = dict(
        v=1, encoding="o200k_base, ordinary, tiktoken-rs 0.12.1",
        scope="Fixed executable programs, no model invocation or billing. Sum token counts per message.",
        program="Modeling text alone. Blender setup and export are excluded.",
        shared="Common task plus JSON source plus common checked-success reply. Assumes an installed wrapper per tool.",
        shell="Common task plus JSON argv for the executed command plus common checked-success reply.",
        diagnostic="Unfiltered stdout and stderr separately, excluded from both exchanges. One fresh process per export.",
        exclusions="No discovery, documentation, system text, retries, thought, image tokens, model-specific framing or caching.",
        versions=versions, fixtures=hashes, overall=summarize(rows), groups=groups, cases=rows,
    )
    dst.write_text(json.dumps(dest, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print("verified", len(rows), compact(dest["overall"]), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out")
    parser.add_argument("--counter", default="theo-measure")
    main(parser.parse_args())
