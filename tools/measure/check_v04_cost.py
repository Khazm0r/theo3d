"""Count actual request bytes for all 12 visual tasks. For the six unlit color
views, also render and count independent, self-contained Blender programs.
"""
import argparse
from collections import defaultdict
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from check_v04_images import TASKS, SIMPLE, recipe, concrete, launch, digest, ROOT
from color_programs import SETUP, PROGRAMS, DRAW
from read_png import read, error_rgb


def compact(text):
    return ";".join(line for raw in text.splitlines() if (line := raw.split("#", 1)[0].strip()))


def compare(exe, blender, task, args, folder, count):
    name = task["id"]
    source = task["model"]
    offset = 1
    if args[0] == "-f":
        source = compact((ROOT / source).read_text(encoding="utf-8"))
        offset = 2
    assert "'" not in source and args[offset] == "--size"
    options = args[offset:]
    command = f"theo '{source}' " + " ".join(options) + " -o x.png\n"
    fragment = source + " " + " ".join(options[:2] + options[6:])
    assert options[2:6] == ["--samples", "1", "--pass", "albedo"]
    data = launch(exe, [source, *options], folder / "x.png", folder)
    assert data["ok"]
    theo = read(folder / "x.png")
    w, h, view, _ = SIMPLE[name]
    dim = str(w) if w == h else f"{w}x{h}"
    short = ["-v", f"{view}:albedo:{dim}:1"] + ["-p" if k == "--paint" else k for k in options[8:]]
    shortcut = f"theo '{source}' " + " ".join(short) + " -o x.png\n"
    previous = digest(folder / "x.png")
    launch(exe, [source, *short], folder / "x.png", folder)
    assert previous == digest(folder / "x.png")
    script = folder / "view.py"
    python = SETUP + PROGRAMS[name] + DRAW
    script.write_bytes(python.encode("utf-8"))
    # Separate output directory. Neither renderer can consume the other's file.
    other = folder / "independent"
    other.mkdir()
    proc = subprocess.run([blender, "-b", "--factory-startup", "--disable-autoexec",
                           "--python-exit-code", "1", "--python", script],
                          cwd=other, capture_output=True, timeout=120)
    if proc.returncode:
        raise RuntimeError(proc.stdout[-2000:], proc.stderr[-2000:])
    frame = read(other / "x.png")
    errors = error_rgb(frame, theo)
    mismatch = sum(a != b for a, b in zip(frame.data[3::4], theo.data[3::4]))
    mismatched_rgba = sum(frame.data[i:i+4] != theo.data[i:i+4] for i in range(0, len(frame.data), 4))
    print(name, "RGB", errors, "mask mismatches", mismatch, "RGBA mismatches", mismatched_rgba, flush=True)
    assert errors["peak"] <= 1 and mismatch == 0
    return dict(id=name, group=task["group"], theo_source=command, blender_source=python,
                short_source=shortcut, short=count(shortcut),
                theo=count(command), blender=count(python),
                theo_fragment=count(fragment), blender_fragment=count(PROGRAMS[name]),
                pixels=frame.width * frame.height, mismatch_alpha=mismatch,
                mismatch_rgba=mismatched_rgba, errors=errors,
                theo_pixel_sha256=hashlib.sha256(theo.data).hexdigest(),
                blender_pixel_sha256=hashlib.sha256(frame.data).hexdigest())


def controls(exe, folder, count):
    rows = []
    for task in json.loads((Path(__file__).parent / "visual_controls.json").read_bytes()):
        src, view, channel = task["model"], task["view"], task["pass"]
        size, samples = task["size"], str(task["samples"])
        full = ["--view", view, "--pass", channel, "--size", size, "--samples", samples]
        short = ["-v", f"{view}:{channel}:{size}:{samples}"]
        for field in ("height", "fov"):
            if field in task:
                for flags in (full, short):
                    flags += ["--" + field, str(task[field])]
        for paint in task.get("paint", []):
            full += ["--paint", paint]
            short += ["-p", paint]
        def verify(flags):
            dest = folder / "verify.png"
            frame = launch(exe, [src, *flags], dest, folder, True)
            return frame, digest(dest)
        a = verify(full)
        assert a == verify(short), task["id"]
        def script(flags):
            return f"theo '{src}' " + " ".join(flags) + " -o x.png\n"
        rows.append(dict(id=task["id"], full=count(script(full)), short=count(script(short)),
                         sha256=a[1], same_camera_and_pixels=True))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo", type=Path)
    parser.add_argument("measure", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--blender", default="blender")
    cfg = parser.parse_args()
    exe, measure = [p.resolve(strict=True) for p in (cfg.theo, cfg.measure)]

    @lru_cache(maxsize=256)
    def count(value):
        data = value.encode("utf-8")
        answer = json.loads(subprocess.run([measure, "count"], input=data, capture_output=True,
                                           check=True, timeout=30).stdout)
        assert answer["bytes"] == len(data)
        return answer["tokens"]

    cases, pairs = [], []
    # Blender interprets braces in output paths as template variables. Some
    # sandbox TEMP paths contain literal braces. Use the report directory.
    cfg.output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=cfg.output.resolve().parent) as tmp:
        checks = controls(exe, Path(tmp), count)
        for task in TASKS:
            name = task["id"]
            args, look = recipe(task)
            folder = Path(tmp) / name
            folder.mkdir()
            source = task["model"]
            extras = {}
            display = args[:]
            if args[0] == "-f":
                extras[source] = (ROOT / source).read_text(encoding="utf-8")
            else:
                display[0] = "'" + display[0] + "'"
            if look is not None:
                extras["frame.json"] = json.dumps(look, separators=(",", ":"))
                (folder / "frame.json").write_text(extras["frame.json"], encoding="utf-8")
            elif "--look" in args:
                key = args[args.index("--look") + 1]
                extras[key] = (ROOT / key).read_text(encoding="utf-8")
            command = "theo " + " ".join(display) + " -o x.png\n"
            response = launch(exe, concrete(args), folder / "x.png", folder)
            assert response["ok"]
            reply = json.dumps(response, separators=(",", ":"), sort_keys=True) + "\n"
            parts = {k: count(v) for k, v in extras.items()}
            row = dict(id=name, group=task["group"], command=command, command_tokens=count(command),
                       file_tokens=parts, reply_tokens=count(reply), sha256=digest(folder / "x.png"),
                       request_tokens=count(command) + sum(parts.values()))
            cases.append(row)
            if name in PROGRAMS:
                pairs.append(compare(exe, cfg.blender, task, args, folder, count))
    assert len(cases) == 12 and len(pairs) == 6
    totals = defaultdict(lambda: defaultdict(int))
    for pair in pairs:
        for k in ("theo", "short", "blender", "theo_fragment", "blender_fragment", "pixels", "mismatch_rgba", "mismatch_alpha"):
            for group in (pair["group"], "all"):
                totals[group][k] += pair[k]
    files = [ROOT / "skills/theo/references/bilder.md", ROOT / "examples/himmelsuhr.theo",
             ROOT / "examples/looks/himmelsuhr.json"]
    context = {f.name: count(f.read_text(encoding="utf-8")) for f in files}
    for topics in ("image", "paint", "texture", "camera", "light", "image camera paint texture light"):
        context["spec " + topics] = count(subprocess.check_output([exe, "spec", *topics.split()]).decode("utf-8"))
    data = dict(encoding="o200k_base", version=subprocess.check_output([exe, "--version"], text=True).strip(),
                blender=subprocess.check_output([cfg.blender, "--version"], text=True).splitlines()[0],
                method="One PNG per task. Command, separate full files with comments, and success reply. "
                       "The six unlit comparisons use a single self-contained script per side including output. "
                       "Fragments exclude the repeated common setup, renderer and output on each side. "
                       "No tools, agent, image tokens or failed attempts included.",
                context=context, requests=cases, unlit=pairs, totals=totals, controls=checks)
    cfg.output.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(dict(totals["all"]))


if __name__ == "__main__":
    main()
