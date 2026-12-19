"""Visual acceptance on the real CLI. Call from tools/theo.

Checks exact analytic masks and unlit colors, 16 bit depth, PNG metadata,
repeatability, noise against a separate high-sample render, and references.
The Python side reads PNGs, it never creates or modifies images.
"""
from pathlib import Path
import argparse
import hashlib
import json
import math
import subprocess
import tempfile

from read_png import read, error_rgb

ROOT = Path(__file__).resolve().parents[2]
TASKS = json.loads((Path(__file__).parent / "visual_tasks.json").read_text(encoding="utf-8"))
STUDIOS = {"mill": "getriebe", "wagon": "handwagen"}
# Width, height, canonical view and either physical frame height (mask)
# or the requested sRGB albedo (automatically framed).
SIMPLE = {
    "cube": (128, 128, "top", 4),
    "oxide": (256, 256, "front", "a24835"),
    "bore": (240, 160, "top", .05),
    "inside": (128, 128, "top", 4),
    "flange": (256, 256, "top", "268383"),
    "ball": (192, 192, "front", "476895"),
    "stopper": (192, 128, "right", "d49843"),
    "pipe": (160, 160, "bottom", 4),
    "slab": (240, 120, "back", "a7d2ef"),
    "two": (192, 96, "top", ("aa4455", "66dd99")),
}
AUTO_HEIGHT = {"oxide": 2, "flange": .5, "ball": 2, "stopper": 2, "slab": 1.5, "two": 1.5}


def recipe(task):
    name = task["id"]
    source = task["model"]
    cmd = ["-f", source] if source.startswith("examples/") else [source]
    if name in STUDIOS:
        return cmd + ["--look", f"examples/looks/{STUDIOS[name]}.json"], None
    w, h, view, style = SIMPLE[name]
    mask = isinstance(style, (int, float))
    cmd += ["--size", str(w) if w == h else f"{w}x{h}", "--samples", "1",
            "--pass", "mask" if mask else "albedo"]
    if mask:
        look = dict(camera=dict(height=style, **{"from": [0, 0, 1 if view == "top" else -1]}))
        return cmd + ["--look", "frame.json"], look
    cmd += ["--view", view]
    if name == "two":
        return cmd + ["--paint", "a=" + style[0], "--paint", "b=" + style[1]], None
    return cmd + ["--paint", style], None


def inscribed(x, y, radius, sides):
    # Work in the nearest wedge of a regular polygon with a vertex at +X.
    angle = math.atan2(y, x) % (math.tau / sides) - math.pi / sides
    return math.hypot(x, y) * math.cos(angle) <= radius * math.cos(math.pi / sides)


def expected(name, x, y):
    if name in ("cube", "inside", "oxide"):
        return abs(x) <= 1 and abs(y) <= 1
    if name == "bore":
        return abs(x) <= .03 and abs(y) <= .02 and not inscribed(x, y, .009, 48)
    if name == "flange":
        # The eight bolt heads lie entirely inside the annular footprint.
        return inscribed(x, y, .25, 64) and not inscribed(x, y, .12, 64)
    if name == "ball":
        return inscribed(x, y, 1, 48)
    if name == "stopper":
        return abs(x) <= .8 - .2 * y and abs(y) <= 1
    if name == "pipe":
        return inscribed(x, y, 1, 64) and not inscribed(x, y, .5, 64)
    if name == "slab":
        return abs(x) <= 1.5 and abs(y) <= .5
    if name == "two":
        return .5 <= abs(x) <= 1.5 and abs(y) <= .5
    raise KeyError(name)


def verify_simple(name, frame):
    w, h, view, style = SIMPLE[name]
    mask = isinstance(style, (int, float))
    assert (w, h) == (frame.width, frame.height)
    assert (frame.kind, frame.bits, frame.srgb) == ((0, 8, False) if mask else (6, 8, True))
    scale = (style if mask else 1.13 * AUTO_HEIGHT[name]) / h
    hits = 0
    for j in range(h):
        y = (h / 2 - j - .5) * scale
        for i in range(w):
            x = (i + .5 - w / 2) * scale
            hit = expected(name, x, y)
            hits += hit
            if mask:
                value = bytes([255 if hit else 0])
            elif hit:
                color = style[x > 0] if name == "two" else style
                value = bytes.fromhex(color + "ff")
            else:
                value = bytes(4)
            assert frame.at(i, j) == value, (name, i, j, x, y, value, frame.at(i, j))
    return hits


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def launch(exe, args, dest, directory, stats=False):
    cmd = [exe, *args, "-o", dest]
    if stats:
        cmd += ["-m", "image"]
    run = subprocess.run(cmd, capture_output=True, timeout=360, cwd=directory)
    if run.returncode or run.stderr:
        raise RuntimeError(cmd, run.stdout, run.stderr)
    return json.loads(run.stdout)


def concrete(args):
    return [str(ROOT / a) if a.startswith("examples/") else a for a in args]


def simple(exe, temp):
    cases = []
    cube_data = None
    for task in TASKS:
        name = task["id"]
        if name in STUDIOS:
            continue
        args, look = recipe(task)
        args = concrete(args)
        if look is not None:
            (temp / "frame.json").write_text(json.dumps(look), encoding="utf-8")
        png = temp / (name + ".png")
        stats = launch(exe, args, png, temp, True)
        frame = read(png)
        hits = verify_simple(name, frame)
        if name == "cube":
            assert hits == 4096
            cube_data = frame.data
        row = dict(id=name, group=task["group"], pixels=frame.width * frame.height, hits=hits,
                   bytes=png.stat().st_size, sha256=digest(png), mismatches=0)
        if name == "inside":
            assert frame.data == cube_data
            args[args.index("mask")] = "depth"
            stats = launch(exe, args, png, temp, True)
            depth = read(png)
            assert (depth.kind, depth.bits, depth.srgb) == (4, 16, False)
            cam = stats["camera"]
            step = (cam["far"] - cam["near"]) / 65535
            worst = 0
            for i, mask in enumerate(cube_data):
                p = depth.data[4 * i : 4 * i + 4]
                if mask:
                    z = cam["far"] - int.from_bytes(p[:2], "big") * step
                    worst = max(worst, abs(z - 4.) / step)
                    assert p[2:] == b"\xff\xff"
                else:
                    assert p == bytes(4)
            assert worst <= .5
            row.update(depth_max_steps=worst, depth_sha256=digest(png))
        if name == "two":
            gltf = temp / "two.gltf"
            cleaned = [task["model"], "--size", "192x96", "--view", "top", "--paint", "a=aa4455",
                       "--paint", "b=66dd99"]
            launch(exe, cleaned, gltf, temp)
            doc = json.loads(gltf.read_bytes())
            assert [m["primitives"][0]["material"] for m in doc["meshes"]] == [0, 1]
            row["gltf_sha256"] = digest(gltf)
        cases.append(row)
        print(name, hits, flush=True)
    return cases


def repeat(exe, temp):
    rows = []
    look = dict(size=[181, 139], camera={"from": [-1, -3, 2], "fov": 34}, samples=16,
                bounces=3, seed=23, denoise=True, transparent=True, ground="646669",
                materials=[dict(color="baa371", metal=.7, texture=dict(pattern="stone", size=128))])
    (temp / "seed.json").write_text(json.dumps(look), encoding="utf-8")
    outputs = {}
    for channel in ("mask", "depth", "normal", "id", "albedo", "beauty"):
        hashes = set()
        for threads in (1, 4, 32):
            obj = temp / "view.png"
            params = ["s1 32 16", "--look", "seed.json", "--pass", channel, "--threads", str(threads)]
            stat = launch(exe, params, obj, temp, True)
            assert stat["threads"] == threads
            hashes.add(digest(obj))
        assert len(hashes) == 1
        outputs[channel] = read(obj)
        rows.append(dict(channel=channel, workers=[1, 4, 32], sha256=hashes.pop()))
    for key in ("normal", "albedo", "beauty"):
        assert outputs[key].data[3::4] == outputs["mask"].data
    for channel in ("mask", "albedo", "beauty"):
        launch(exe, ["s1 32 16", "--look", "seed.json", "--pass", channel, "--seed", "99"], obj, temp)
        assert (read(obj) == outputs[channel]) == (channel == "mask")
    return rows


def studio(exe, temp, output, name, require):
    opts = ["-f", f"examples/{name}.theo", "--look", f"examples/looks/{name}.json"]
    model = temp / (name + ".glb")
    launch(exe, opts, model, ROOT)
    rows = {}
    for kind, flags in (("fast", ["--samples", "4", "--bounces", "0"]), ("paths", []),
                        ("small", ["--size", "480x450" if name == "himmelsuhr" else "480x320"])):
        path = output / f"{name}-{kind}.png"
        details = launch(exe, opts + flags, path, ROOT, True)
        frame = read(path)
        assert frame.srgb and frame.kind == 6 and frame.bits == 8
        assert frame.data[3::4] == bytes([255]) * (frame.width * frame.height)
        assert len(set(frame.data[0::4])) > 80
        row = dict(size=[frame.width, frame.height], samples=details["samples"], bounces=details["bounces"],
                   denoise=details["denoise"], bytes=path.stat().st_size, sha256=digest(path))
        if require and kind == "small":
            ref = read(ROOT / "docs" / "bilder04" / f"{name}.png")
            errors = error_rgb(frame, ref)
            assert errors["mae"] <= .1 and errors["rmse"] <= .75, (name, errors)
            row["reference"] = errors
        print(name, kind, row["sha256"], flush=True)
        rows[kind] = row
    return dict(name=name, glb_sha256=digest(model), glb_bytes=model.stat().st_size, views=rows)


def noise(exe, temp):
    look = json.loads((ROOT / "examples/looks/getriebe.json").read_bytes())
    look.update(size=[420, 280], denoise=False)
    images, hashes = {}, {}
    for key, samples, seed in (("reference", 512, 1976), ("raw", 16, 42), ("filtered", 16, 42)):
        look.update(samples=samples, seed=seed, denoise=(key == "filtered"))
        style = temp / "scene.json"
        path = temp / (key + ".png")
        style.write_text(json.dumps(look), encoding="utf-8")
        launch(exe, ["-f", "examples/getriebe.theo", "--look", style], path, ROOT)
        images[key] = read(path)
        hashes[key] = digest(path)
    errors = {key: error_rgb(images[key], images["reference"]) for key in ("raw", "filtered")}
    for metric in ("mae", "rmse"):
        assert errors["filtered"][metric] < errors["raw"][metric]
    return dict(size=look["size"], sha256=hashes, reference_samples=512, reference_seed=1976,
                samples=16, seed=42, errors=errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--bootstrap", action="store_true", help="Generate first reference candidates")
    args = parser.parse_args()
    exe = args.theo.resolve(strict=True)
    output = args.output.resolve()
    output.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        temp = Path(tmp)
        rows = simple(exe, temp)
        workers = repeat(exe, temp)
        views = [studio(exe, temp, output, name, not args.bootstrap)
                 for name in (*STUDIOS.values(), "himmelsuhr")]
        data = dict(tests=rows, analytic_pixels=sum(x["pixels"] for x in rows), workers=workers,
                    reference_required=not args.bootstrap, studio=views, noise=noise(exe, temp))
        (output / "images.json").write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")
        print(data["analytic_pixels"], data["noise"]["errors"])


if __name__ == "__main__":
    main()
