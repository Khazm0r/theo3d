"""Walk through a TheoScript area in an empty Godot 4 project and report what is wrong.

    python tools/theo.py walk AREA.ths --godot EXE -o NEW [--renderer all] [-- --screen 1]

A real body goes to every room, along every path and down to each water. The
folder gets walk.json, sheet.jpg and one picture for each place. A window
opens while it runs, without sound. Exit code 0 is clean, 4 found something,
2 could not run.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

HERE = Path(__file__).resolve().parent
RENDERERS = ("forward_plus", "mobile", "gl_compatibility")
# Written on the exit of some drivers and versions, without any effect.
HARMLESS = ("leaked at exit", "still in use at exit", "were leaked", "ObjectDB instances", "RID allocations")


def errors(text):
    """Each error of the engine once, with its number."""
    found = {}
    for line in text.splitlines():
        line = line.strip()
        if "ERROR:" in line and not any(h in line for h in HARMLESS):
            found[line[:300]] = found.get(line[:300], 0) + 1
    return [{"text": k, "count": n} for k, n in found.items()]


def main(argv):
    cut = argv.index("--") if "--" in argv else len(argv)
    argv, extra = argv[:cut], argv[cut + 1:]
    p = argparse.ArgumentParser(prog="theo.py walk", description=__doc__.split("\n\n")[0],
                                epilog="Everything after -- goes to the engine, for example -- --screen 1")
    p.add_argument("theo", help=argparse.SUPPRESS)
    p.add_argument("source", type=Path, help="TheoScript area")
    p.add_argument("--godot", required=True, help="Godot 4 executable. A window opens for a moment.")
    p.add_argument("-o", "--out", required=True, type=Path, help="New folder for walk.json, sheet.jpg and pictures")
    p.add_argument("--library", action="append", default=[], help="Load [NAME=]FILE.thlib. Repeatable.")
    p.add_argument("--tiles", type=float, metavar="METRES", help="Export in tiles that load around the walker, as for a large area")
    p.add_argument("--renderer", choices=(*RENDERERS, "all"), default="forward_plus")
    p.add_argument("--size", default="1280x720", help="Size of the window")
    p.add_argument("--max-ms", type=float, help="Report a slower average frame")
    p.add_argument("--timeout", type=int, default=900, help="Seconds for each renderer")
    args = p.parse_args(argv)
    godot = shutil.which(args.godot)
    if not godot:
        p.error("--godot needs the path of a Godot 4 executable")
    if not args.source.is_file():
        p.error("provide an existing .ths file")
    try:
        width, height = (max(64, min(8192, int(n))) for n in args.size.split("x"))
    except ValueError:
        p.error("--size needs WIDTHxHEIGHT")
    args.out.mkdir()
    try:
        return check(args, godot, extra, width, height)
    except BaseException:
        # Leave nothing behind that looks like a result.
        for folder in (*(args.out / r for r in RENDERERS), args.out):
            if folder.is_dir() and not any(folder.iterdir()):
                folder.rmdir()
        raise


def check(args, godot, extra, width, height):
    out = args.out.resolve()
    chosen = RENDERERS if args.renderer == "all" else (args.renderer,)
    result = {"ok": False, "source": args.source.name, "hints": [], "renderers": {}}
    with tempfile.TemporaryDirectory(prefix="theo_walk_", ignore_cleanup_errors=True) as name:
        project = Path(name)
        (project / "models").mkdir()
        run = sp.run([args.theo, "script", args.source, "--godot-only", "--route", "-o", project / "models/area",
                      *(["--tiles", str(args.tiles)] if args.tiles else []),
                      *("--library=" + spec for spec in args.library)], capture_output=True, timeout=1200)
        receipt = json.loads(run.stdout.decode("utf-8").splitlines()[0]) if run.stdout.strip() else {}
        if run.returncode or not receipt.get("ok"):
            raise RuntimeError(json.dumps(receipt) if receipt else run.stderr.decode("utf-8", "replace")[-1500:])
        result["hints"] = receipt.get("hints", [])
        (project / "route.json").write_text(json.dumps(receipt["route"]), encoding="utf-8")
        for script in ("walk.gd", "tour.gd"):
            shutil.copyfile(HERE / script, project / script)
        env = dict(os.environ)
        env.update({k: name for k in ("APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")})
        # Silent unless --audio-driver stands after --. The window leaves the focus where it is.
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Theo walk"\n[audio]\ndriver/driver="Dummy"\n[display]\n'
            f'window/size/viewport_width={width}\nwindow/size/viewport_height={height}\nwindow/vsync/vsync_mode=0\nwindow/size/no_focus=true\n',
            encoding="utf-8")

        def start(*step):
            run = sp.run([godot, "--path", name, *step], env=env, stdout=sp.PIPE, stderr=sp.STDOUT, timeout=args.timeout)
            return run.returncode, run.stdout.decode("utf-8", "replace")

        code, text = start("--headless", "--import")
        if code or errors(text):
            raise RuntimeError("Godot could not import the area.\n" + text[-1500:])
        for renderer in chosen:
            folder = out / renderer if len(chosen) > 1 else out
            folder.mkdir(exist_ok=True)
            code, text = start("--rendering-method", renderer, *extra, "--script", "res://tour.gd", "--",
                               "res://route.json", folder.as_posix())
            if "THEO_TOUR " not in text:
                why = "" if errors(text) else " It needs a screen and a graphics driver."
                raise RuntimeError(f"Godot stopped in {renderer} ({code}).{why}\n" + text[-1500:])
            answer = json.loads(text.split("THEO_TOUR ")[-1].splitlines()[0])
            for e in errors(text):
                answer["issues"].append({"why": "engine", "fix": e["text"], "count": e["count"]})
            speed = answer["frames"]
            if args.max_ms and speed["average_ms"] > args.max_ms:
                answer["issues"].append({"why": "slow", "at": speed["slowest"]["at"],
                                         "fix": f"{speed['average_ms']} ms for a frame, {speed['triangles']} triangles: fewer copies, lod= or quality standard"})
            result["renderers"][renderer] = answer
    result["ok"] = not result["hints"] and all(not r["issues"] for r in result["renderers"].values())
    with (out / "walk.json").open("x", encoding="utf-8", newline="\n") as f:
        json.dump(result, f, indent=1, ensure_ascii=True)
        f.write("\n")
    # The list of pictures is long and stands in the file.
    for r in result["renderers"].values():
        r["shots"] = len(r["shots"])
    print(json.dumps({**result, "output": str(out)}, separators=(",", ":"), ensure_ascii=True))
    return 0 if result["ok"] else 4


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError, RuntimeError, KeyError, sp.TimeoutExpired) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}), file=sys.stderr)
        sys.exit(2)
