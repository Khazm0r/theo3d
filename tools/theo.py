#!/usr/bin/env python3
"""Run the Theo in this source tree or unpacked download. Python 3.10+, standard library only.

    python tools/theo.py doctor [-o NEW] [--device cpu|auto|gpu] [--against REPORT]
    python tools/theo.py compare FIRST/review.json SECOND/review.json
    python tools/theo.py library save AREA.ths -o NEW.thlib
    python tools/theo.py script AREA.ths --library KIT.thlib --review --brief -o NEW
    python tools/theo.py review NEW
    python tools/theo.py godot AREA.ths --godot EXE -o NEW [--concept PICTURE]
    python tools/theo.py walk AREA.ths --godot EXE -o NEW [--renderer all] [-- --screen 1]
    python tools/theo.py batch -o NEW --mode check [--library KIT.thlib] A.ths B.ths
    python tools/theo.py [--cpu-only] path
    python tools/theo.py [--cpu-only] <native Theo command ...>

In a checkout the launcher builds into its own Cargo target folder. In an
unpacked download it uses the finished executable beside README.md. Inputs and outputs are resolved
from the caller's directory. It never consults a global Theo for execution.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess as sp
import sys
import tempfile
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples/script"
REQUIRED = ("script", "areas", "library", "brief", "sculpt", "normal_bake", "nature", "caustics", "meshopt")
MODES = {"check": ["--check"], "review": ["--review"], "preview": ["--preview"],
         "godot": ["--godot-only"], "stage": ["--godot-stage"], "meshopt": ["--meshopt"], "glb": []}
DEVICES = ("cpu", "auto", "gpu")
BINARY = "theo.exe" if os.name == "nt" else "theo"
PACKAGE = "theo-package.json"  # Written by tools/package.py, absent from a checkout.


def encode(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=True, allow_nan=False)


def write_json(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as f:
        json.dump(value, f, ensure_ascii=True, indent=2, allow_nan=False)
        f.write("\n")


def read_json(path):
    if path.stat().st_size > 1024 * 1024:
        raise ValueError(f"{path.name} exceeds 1 MiB")
    return json.loads(path.read_text(encoding="utf-8-sig"))


def inputs():
    files = [ROOT / f for f in ("Cargo.toml", "Cargo.lock", "build.rs")]
    for parent in ("", "crates/geom", "crates/render", "crates/io"):
        if parent:
            files.append(ROOT / parent / "Cargo.toml")
        files.extend(p for p in (ROOT / parent / "src").rglob("*")
                     if p.suffix in (".rs", ".gd", ".wgsl", ".gdshader", ".ths", ".txt", ".json", ".js", ".html")
                     and p.is_file() and not p.is_symlink())
    for path in sorted(files, key=lambda p: p.relative_to(ROOT).as_posix()):
        yield path.relative_to(ROOT).as_posix().encode() + b"\0"
        yield path.read_bytes().replace(b"\r\n", b"\n") + b"\0"


def package():
    """Description of an unpacked download, None in a source tree."""
    path = ROOT / PACKAGE
    if (ROOT / "Cargo.toml").exists() or not path.is_file():
        return None
    data = read_json(path)
    if type(data) is not dict or data.get("v") != 1 or not all(type(data.get(k)) is str for k in ("exe", "sha256", "source_id", "target")):
        raise ValueError(f"Invalid {PACKAGE}. Unpack the download again.")
    return data


def bundled(record, cpu):
    if cpu:
        raise RuntimeError("--cpu-only needs the source tree and Rust. With this download use --device cpu.")
    path = ROOT / record["exe"]
    if record["exe"] != BINARY:
        raise RuntimeError(f"This download is for {record['target']}. Get the one for your system.")
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != record["sha256"]:
        raise RuntimeError(f"{BINARY} is missing or differs from this download. Unpack it again into a new folder.")
    return path


def source_id():
    record = package()
    if record:
        return record["source_id"]
    # Match build.rs even in an exported ZIP without a Git database.
    value = 0xcbf29ce484222325
    for part in inputs():
        for byte in part:
            value = ((value ^ byte) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def invoke(exe, *args, env=None, timeout=600):
    p = sp.run([exe, *args], input=b"", stdout=sp.PIPE, stderr=sp.PIPE, env=env, timeout=timeout)
    if p.returncode:
        raise RuntimeError((p.stdout or p.stderr)[:2000].decode("utf-8", "replace").strip())
    value = json.loads(p.stdout)
    if type(value) is not dict or value.get("ok") is not True:
        raise ValueError("unexpected Theo response")
    return value


def local(cpu):
    record = package()
    if record:
        return bundled(record, cpu)
    # Fast path checks file contents, even with preserved mtimes. Check the
    # native identifier on each rebuild and during calibration.
    digest = hashlib.sha256()
    for chunk in inputs():
        digest.update(chunk)
    stamp = digest.hexdigest()
    dest = ROOT / "target" / ("agent-cpu" if cpu else "agent")
    path = dest / "release" / BINARY
    marker = dest / "built.json"
    try:
        record = read_json(marker)
        if record.get("stamp") == stamp and path.is_file() and record.get("exe") == hashlib.sha256(path.read_bytes()).hexdigest():
            return path
    except (OSError, ValueError, AttributeError):
        pass
    if not shutil.which("cargo"):
        raise RuntimeError("Need Rust 1.85+ with Cargo and a native linker for the first build. See README.md.")
    wanted = source_id()
    for folder in (dest, dest / ("fresh-" + stamp[:12])):
        build = ["cargo", "build", "--release", "--locked", "--target-dir", folder]
        if cpu:
            build.append("--no-default-features")
        env = os.environ.copy()
        env.pop("CARGO_BUILD_TARGET", None)
        if sp.run(build, cwd=ROOT, env=env, stdout=sys.stderr).returncode:
            raise RuntimeError("Cargo build failed. Check the compiler, linker and locked dependencies above.")
        candidate = folder / "release" / BINARY
        info = invoke(candidate, "info")
        if info.get("source_id") == wanted and info.get("gpu_build") == (not cpu):
            if candidate != path:
                # A restored incremental cache may contain newer files than
                # this checkout. Only replace our own dedicated executable.
                tmp = path.with_name(uuid.uuid4().hex + ".tmp")
                shutil.copy2(candidate, tmp)
                os.replace(tmp, path)
            tmp = marker.with_name(uuid.uuid4().hex + ".tmp")
            write_json(tmp, {"stamp": stamp, "exe": hashlib.sha256(path.read_bytes()).hexdigest()})
            os.replace(tmp, marker)
            return path
    raise RuntimeError("Source identifier differs after a fresh build. Check the extracted source tree.")


def report(path):
    if path.is_dir():
        path = path / ("doctor.json" if (path / "doctor.json").is_file() else "review.json")
    data = read_json(path)
    if type(data) is dict and data.get("kind") == "doctor":
        outer, data = data, data.get("review")
        if (outer.get("v") != 1 or type(data) is not dict or type(outer.get("ok")) is not bool
                or type(outer.get("issues")) is not list or outer.get("source_id") != data.get("source_id")):
            raise ValueError("Invalid doctor.json v1")
        # A failed import or a failed reference check is outside the nested render.
        data["calibration"] = {"ok": outer["ok"], "issues": outer["issues"], "library": outer.get("library")}
    if type(data) is not dict or data.get("v") != 1 or data.get("kind") != "review":
        raise ValueError("Need review.json or doctor.json v1")
    for field in ("script_id", "source_id", "geometry_id", "shading_id", "placement_id", "studio_id"):
        if not isinstance(data.get(field), str) or not data[field]:
            raise ValueError(f"Missing {field}")
    if not isinstance(data.get("views"), list) or len(data["views"]) != 2:
        raise ValueError("Need both review views")
    if not isinstance(data.get("issues"), list) or not all(isinstance(v, dict) for v in data["views"]):
        raise ValueError("Invalid review issues or views")
    return data


def comparison(a, b):
    changed = []
    hints = []
    for key, hint in (
        ("source_id", "Use the same source revision and rebuild from the project folder."),
        ("script_id", "Share the same .ths file. A concept or prompt alone does not fix a model."),
        ("seed", "Match the world seed and per-object seeds."),
        ("quality", "Match quality profiles and any hand-edited geometry."),
        ("draft", "Rebuild both without --draft before judging materials."),
        ("geometry_id", "Compare silhouettes, model options, segmentation and subdivision."),
        ("placement_id", "Check variants, distributions, terrain and per-instance transforms."),
        ("shading_id", "Check material definitions, baked maps, atlas settings and vertex data."),
        ("studio_id", "Match camera, lighting, studio overrides and sampling."),
    ):
        if a[key] != b[key]:
            changed.append(key)
            hints.append(hint)
    if any(a[k] != b[k] for k in ("models", "instances", "triangles", "stored_triangles", "parts", "colliders")):
        changed.append("counts")
        hints.append("Check model, placement, triangle, part and collision counts.")
    if a["surfaces"] != b["surfaces"]:
        changed.append("surfaces")
        hints.append("Check automatic baking and mapped surfaces before comparing previews.")
    calibration = [r.get("calibration") for r in (a, b)]
    if any(d and (not d["ok"] or d["issues"]) for d in calibration):
        changed.append("calibration")
        hints.append("Fix failed calibration or import checks before comparing.")
    if all(calibration) and calibration[0]["library"] != calibration[1]["library"]:
        changed.append("library")
        hints.append("Check mesh, normal and PBR map counts in the Godot library.")
    if a["issues"] != b["issues"]:
        changed.append("issues")
        hints.append("Read the different review warnings and inspect both views.")
    scores = []
    for i, (x, y) in enumerate(zip(a["views"], b["views"])):
        v = grid_error(x["metrics"]["rgb_grid"], y["metrics"]["rgb_grid"])
        scores.append(round(v, 3))
        if v > 5.0:
            changed.append("image_" + str(i + 1))
    if max(scores) > 5:
        hints.append("Inspect both image pairs side by side. The coarse colour grid differs.")
    matches = all(a[k] == b[k] for k in ("geometry_id", "placement_id", "shading_id"))
    devices = [[v["renderer"]["device"] for v in x["views"]] for x in (a, b)]
    if devices[0] != devices[1]:
        hints.append("Use --device cpu on both systems for calibration. GPU noise may differ.")
    if not hints:
        hints.append("Compare both PNGs. In Godot inspect world.tscn, active LOD, lighting and imported normal maps.")
    return {"ok": not changed, "model_payload_matches": matches, "differences": changed,
            "rgb_grid_mae": scores, "devices": devices, "issues": [a["issues"], b["issues"]],
            "calibration": calibration, "next": hints}


def grid_error(x, y):
    def flat(grid):
        if not isinstance(grid, list) or len(grid) != 48 or not all(isinstance(c, list) and len(c) == 3 for c in grid):
            raise ValueError("Expected 8 x 6 RGB cells")
        values = [n for c in grid for n in c]
        if not all(type(n) in (float, int) and 0 <= n <= 255 for n in values):
            raise ValueError("Invalid RGB cell")
        return values
    return sum(abs(a - b) for a, b in zip(flat(x), flat(y))) / 144


def glb_check(path):
    with path.open("rb") as f:
        magic, version, length, size, kind = struct.unpack("<4sIII4s", f.read(20))
        if (magic, version, length, kind) != (b"glTF", 2, path.stat().st_size, b"JSON") or size > 8388608:
            raise ValueError("Invalid library header")
        doc = json.loads(f.read(size))
    return {"meshes": len(doc["meshes"]), "normals": sum("normalTexture" in m for m in doc["materials"]),
            "pbr": sum("metallicRoughnessTexture" in m.get("pbrMetallicRoughness", {}) for m in doc["materials"])}


def doctor(exe, argv):
    p = argparse.ArgumentParser(description="Calibrate this Theo with the same two views on every machine.")
    p.add_argument("-o", "--out", type=Path, help="New empty destination. Default: a fresh folder inside out/.")
    p.add_argument("--godot", help="Also import and verify the resulting scene in an isolated project with this Godot console executable")
    p.add_argument("--against", type=Path, help="Peer review.json, its folder or doctor.json")
    p.add_argument("--device", choices=DEVICES, default="cpu")
    args = p.parse_args(argv)
    info = invoke(exe, "info", "--check")
    missing = [k for k in REQUIRED if info["check"].get(k) is not True]
    if missing or info.get("source_id") != source_id() or info["contracts"].get("areas") != 1:
        raise RuntimeError(f"Wrong native build or missing functions: {missing}")
    ref = read_json(EXAMPLES / "study-reference.json")
    if args.out:
        target = args.out
        target.mkdir()
    else:
        (ROOT / "out").mkdir(exist_ok=True)
        target = Path(tempfile.mkdtemp(prefix="doctor-", dir=ROOT / "out"))
    issues = []
    simple = invoke(exe, "script", EXAMPLES / "allee.ths", "--check")
    if [simple[k] for k in ("models", "instances", "triangles")] != [1, 8, 10496]:
        issues.append("allee")
    study = EXAMPLES / "study.ths"
    invoke(exe, "script", study, "-o", target / "views", "--review", "--device", args.device)
    checked = report(target / "views")
    issues.extend(checked["issues"])
    for k in ("script_id", "models", "instances", "triangles", "stored_triangles", "parts", "surfaces", "quality", "seed"):
        if checked[k] != ref[k]:
            issues.append(k)
    for i, image in enumerate(checked["views"]):
        if grid_error(image["metrics"]["rgb_grid"], ref["grids"][i]) > 5.0:
            issues.append("image_" + str(i + 1))
    stage = target / "godot"
    handoff = invoke(exe, "script", study, "-o", stage, "--godot-stage")
    if sorted(x.name for x in stage.iterdir()) != ["library.glb", "world.gd", "world.tscn"]:
        issues.append("files")
    body = glb_check(stage / "library.glb")
    if body != ref["library"] or handoff["triangles"] != checked["triangles"]:
        issues.append("library")
    found = shutil.which("theo")
    different = bool(found and (Path(found).stat().st_size != exe.stat().st_size or
                                hashlib.sha256(Path(found).read_bytes()).digest() != hashlib.sha256(exe.read_bytes()).digest()))
    result = {"kind": "doctor", "v": 1, "source_id": info["source_id"], "theo": info["theo"],
              "gpu_build": info["gpu_build"], "path_binary_differs": different, "review": checked,
              "library": body, "issues": issues, "ok": not issues}
    if args.godot:
        cmd = [sys.executable, "-B", ROOT / "tools/engine/area.py", args.godot, stage, target / "views/review.json"]
        check = sp.run(cmd, capture_output=True, timeout=400)
        if check.returncode:
            issues.append("godot")
            result["ok"] = False
            print((check.stderr or check.stdout)[-1500:].decode("utf-8", "replace"), file=sys.stderr)
        else:
            result["import"] = json.loads(check.stdout)
    if args.against:
        candidate = {**checked, "calibration": {"ok": result["ok"], "issues": issues, "library": body}}
        result["comparison"] = comparison(report(args.against), candidate)
        result["ok"] = result["ok"] and result["comparison"]["ok"]
    write_json(target / "doctor.json", result)
    result.pop("review")
    result["device"] = checked["views"][0]["renderer"]["device"]
    result["output"] = str(target)
    result["next"] = "Open views/world.png and views/angle.png. Share doctor.json for comparison."
    print(encode(result))
    return 0 if result["ok"] else 4


def godot(exe, argv):
    p = argparse.ArgumentParser(description="Take a picture of an area in an empty Godot 4 project and compare it with a concept.")
    p.add_argument("source", type=Path, help="TheoScript area")
    p.add_argument("--godot", required=True, help="Godot 4 executable. A window opens for a moment.")
    p.add_argument("-o", "--out", required=True, type=Path, help="New folder for godot.png and concept.png")
    p.add_argument("--concept", type=Path, help="Picture to compare with, PNG, JPEG or WebP")
    p.add_argument("--library", action="append", default=[], help="Load [NAME=]FILE.thlib. Repeatable.")
    p.add_argument("--renderer", choices=("forward_plus", "mobile", "gl_compatibility"), default="forward_plus")
    cut = argv.index("--") if "--" in argv else len(argv)
    args, extra = p.parse_args(argv[:cut]), argv[cut + 1:]  # For the engine, such as --screen 1.
    engine = shutil.which(args.godot)
    if not engine:
        p.error("--godot needs the path of a Godot 4 executable")
    if args.concept and not args.concept.is_file():
        p.error("--concept needs an existing picture")
    args.out.mkdir()
    out = args.out.resolve()
    with tempfile.TemporaryDirectory(prefix="theo_picture_", ignore_cleanup_errors=True) as name:
        project = Path(name)
        (project / "models").mkdir()
        receipt = invoke(exe, "script", args.source, "-o", project / "models/area", "--godot-stage",
                         *("--library=" + spec for spec in args.library))
        w, h = receipt["stage"]["size"]
        size = [max(1, round(n * 1280 / max(w, h))) for n in (w, h)]
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Theo picture"\n[audio]\ndriver/driver="Dummy"\n[display]\n'
            'window/size/viewport_width=320\nwindow/size/viewport_height=180\nwindow/size/no_focus=true\n'
            f'[rendering]\nrenderer/rendering_method="{args.renderer}"\n', encoding="utf-8")
        shutil.copyfile(ROOT / "tools/engine/picture.gd", project / "picture.gd")
        env = dict(os.environ)
        env.update({k: name for k in ("APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")})
        shot = ["--rendering-method", args.renderer, *extra, "--script", "res://picture.gd", "--",
                *map(str, size), str(out / "godot.png")]
        for step in (["--headless", "--import"], shot):
            run = sp.run([engine, "--path", name, *step], env=env, stdout=sp.PIPE, stderr=sp.STDOUT, timeout=600)
            text = run.stdout.decode("utf-8", "replace")
            if run.returncode or "SCRIPT ERROR" in text:
                raise RuntimeError("Godot could not take the picture. It needs a screen and a graphics driver.\n" + text[-1500:])
    if "THEO_PICTURE " not in text or not (out / "godot.png").is_file():
        raise RuntimeError("Godot wrote no picture.\n" + text[-1500:])
    result = {"ok": True, "godot": str(out / "godot.png"), "size": size, "renderer": args.renderer,
              "adapter": text.split("THEO_PICTURE ")[-1].splitlines()[0].strip()}
    if args.concept:
        concept = invoke(exe, "concept", args.concept, out / "godot.png", "-o", out / "concept.png")
        result["concept"] = {k: v for k, v in concept.items() if k not in ("ok", "v")}
    write_json(out / "godot.json", result)
    print(encode(result))
    return 0


def batch(exe, argv):
    p = argparse.ArgumentParser(description="Run a finite list of independent TheoScript jobs, preserving input order.")
    p.add_argument("-o", "--out", required=True, type=Path)
    p.add_argument("--mode", choices=MODES, default="check")
    p.add_argument("--library", action="append", default=[], help="Load [NAME=]FILE.thlib for all jobs. Repeatable.")
    p.add_argument("--brief", action="store_true", help="Add a compact report to each review")
    p.add_argument("--workers", type=int, choices=range(1, 9), default=4)
    p.add_argument("--device", choices=DEVICES, default=None)
    p.add_argument("--draft", action="store_true")
    p.add_argument("sources", nargs="+", type=Path)
    args = p.parse_args(argv)
    if args.brief and args.mode != "review":
        p.error("--brief needs --mode review")
    if len(args.sources) > 256:
        p.error("provide at most 256 source files")
    if args.device and args.mode not in ("review", "preview"):
        p.error("--device needs review or preview")
    if args.draft and args.mode not in ("check", "review", "preview"):
        p.error("--draft needs check, review or preview")
    if any(not f.is_file() for f in args.sources):
        p.error("provide existing, local .ths files")
    threads = min(64, max(1, int(os.environ.get("THEO_JOBS", os.cpu_count() or 1))))
    workers = min(args.workers, len(args.sources), threads)
    if args.device in ("auto", "gpu"):
        workers = 1  # Avoid N independent copies of a large scene on one GPU.
    args.out.mkdir()
    jobs = min(32, threads // workers)
    env = dict(os.environ, THEO_JOBS=str(jobs))

    def one(index):
        source = args.sources[index].resolve()
        target = f"{index + 1:04d}"
        cmd = [exe, "script", source, "--stats", *MODES[args.mode]]
        cmd.extend("--library=" + spec for spec in args.library)
        if args.brief:
            cmd.append("--brief")
        if args.mode != "check":
            cmd.extend(["-o", args.out / target])
        if args.device:
            cmd.extend(["--device", args.device])
        if args.draft:
            cmd.append("--draft")
        try:
            result = invoke(*cmd, env=env)
        except (ValueError, RuntimeError, OSError, sp.TimeoutExpired) as e:
            result = {"ok": False, "error": str(e)}
        return {"source": source.name, "id": target, **result}

    start = time.perf_counter()
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
        rows = list(pool.map(one, range(len(args.sources))))
    failed = sum(not r["ok"] for r in rows)
    attention = sum(bool(r.get("review", {}).get("issues")) for r in rows)
    result = {"ok": failed == 0, "mode": args.mode, "count": len(rows), "failed": failed,
              "attention": attention, "workers": workers, "jobs_per_worker": jobs,
              "seconds": round(time.perf_counter() - start, 4)}
    write_json(args.out / "batch.json", {**result, "results": rows})
    print(encode(result))
    return 4 if failed else 0


def main(args):
    cpu = args[:1] == ["--cpu-only"]
    if cpu:
        args = args[1:]
    if not args or args == ["--help"]:
        print(__doc__)
        return 0
    if args[0] == "compare":
        if len(args) != 3:
            raise ValueError("compare needs two paths to review.json or doctor.json")
        result = comparison(*(report(Path(p)) for p in args[1:]))
        print(encode(result))
        return 0 if result["ok"] else 4
    exe = local(cpu)
    if args[0] == "doctor":
        return doctor(exe, args[1:])
    if args[0] == "godot":
        return godot(exe, args[1:])
    if args[0] == "walk":
        return sp.run([sys.executable, "-B", ROOT / "tools/engine/tour.py", exe, *args[1:]]).returncode
    if args[0] == "batch":
        return batch(exe, args[1:])
    if args == ["path"]:
        print(exe)
        return 0
    return sp.run([exe, *args]).returncode


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError, RuntimeError, KeyError, TypeError, AttributeError,
            struct.error, sp.TimeoutExpired) as exc:
        print(encode({"ok": False, "error": str(exc)}), file=sys.stderr)
        sys.exit(2)
