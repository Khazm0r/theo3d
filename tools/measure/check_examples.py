"""Run the guide commands in isolated folders, always with an explicit local binary."""
import argparse
import json
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]

# Only run these fixed argument lists. Never execute commands read from Markdown.
COMMANDS = {
    "README.md": [
        "theo info --check",
        "theo script examples/script/court.ths --check --draft",
        "theo script examples/script/court.ths -o look --review --brief --device auto",
        "theo script examples/script/court.ths -o game --godot-only",
        "theo 'b2;c.5 4;-' -m g",
        "theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png",
        "theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb",
        "theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 --distances 8,25 --godot -o cart",
        "theo generate examples/generate/house.json -o house --preview",
        "theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats",
    ],
    "docs/tour.md": [
        "theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats",
        "theo -f examples/sun-compass.json --look examples/looks/sun-compass.json --device auto --stats -o compass.png",
        "theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png",
        "theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png",
        "theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo",
        "theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb",
        "theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png",
    ],
    "docs/profiles.md": [
        "theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png",
        "theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json -o lantern.glb",
        "theo game -f examples/tide-lantern.json --look examples/looks/tide-lantern.json -o lantern-asset",
    ],
    "docs/cli.md": [
        "theo info --check",
        "theo 'p.6 .35 .1 32' -m t",
        "theo 'p.6 .35 .1 32' -v iso:beauty:384:8 -p brass -o ring.png",
        "theo -f examples/lochplatte.theo --plan",
        "theo -f examples/lochplatte.json -s -o plate.glb",
        "theo agent examples/agent/abstand.json --source",
        "theo generate examples/generate/house.json -o house --preview",
        "theo game -f house/model.json --look house/look.json --godot -o house-asset",
        "theo world examples/world/forest.json -o grove --godot"
    ],
    "docs/world.md": [
        "theo world examples/world/forest.json -o grove --godot",
        "theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats",
        "theo world examples/world/scale.json -o forest50k",
        "theo script area.ths -o out/area --godot-only --tiles 250",
        "theo script west.ths -o out/world/west --godot-only --tiles 250",
        "theo script east.ths -o out/world/east --godot-only --tiles 250",
        "theo join out/world"
    ],
    "docs/generate.md": [
        "theo generate examples/generate/house.json -o house --preview",
        "theo -f house/model.json --look house/look.json -o cottage.glb",
        "theo game --recipe examples/generate/pine.json --lod 800,480 --distances 12,30 --godot -o fir",
        "theo game --recipe examples/generate/terrain.json --lod 1000,600 --godot -o hillside"
    ],
    "docs/surfaces.md": [
        "theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 -o cart-tiles",
        "theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --atlas 512 --padding 2 --lod 5000,2000 -o cart-atlas",
        "theo game 's1 16 8@x2~x' --look examples/game/stone.json --atlas 256 --lod 320 -o stone"
    ],
    "docs/game.md": [
        "theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --lod 5000,2000 --distances 8,25 --colliders 4 --resolution 512 --godot --stats -o cart",
        "theo game 'rim:p1 .9 .2 64' --lod 160 --resolution 256 --colliders 0 -o rim",
        "theo game 'a:s1 16 8;b:s1 16 8@x4' --keep a --lod 320 -o pair"
    ]
}

# Small areas for the commands that work on a script of the reader.
SCRIPTS = {
    "docs/world.md": {
        "area.ths": "world Area seed=5\nlandscape 500,500 relief=9 ground=meadow\n",
        "west.ths": "world West seed=5\nlandscape 500,500 relief=9 edge=open ground=meadow\n",
        "east.ths": "world East seed=5 origin=500,0\nlandscape 500,500 relief=9 edge=open ground=meadow\n",
    }
}


def read(path):
    return json.loads(path.read_bytes())


def invoke(exe, cwd, args, data=None, expected=0):
    proc = subprocess.run([exe, *args], input=data or b"", cwd=cwd,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=300)
    assert proc.returncode == expected, (args, proc.returncode, proc.stdout[-600:], proc.stderr[-600:])
    assert not proc.stderr and proc.stdout.count(b"\n") == 1, args
    return json.loads(proc.stdout)


def verify_result(root, args, reply):
    if args[0] == "info":
        assert reply["check"]["ok"] and reply["v"] == 1
    if args[0] == "join":
        assert all((root / args[1] / name).is_file() for name in ("world.tscn", "stream.gd"))
    if "--tiles" in args:
        target = root / args[args.index("-o") + 1]
        assert reply["ok"] and reply["area"].lower() == target.name
        assert (target / "world.tscn").is_file() and list(target.glob("tile_*.tscn"))
        return
    if args[0] == "script":
        assert reply["ok"] and reply["area"] == "Glockenhof"
        target = root / args[args.index("-o") + 1] if "-o" in args else None
        if "--review" in args:
            for name in ("world.png", "angle.png"):
                assert (target / name).read_bytes().startswith(b"\x89PNG")
            assert read(target / "review.short.json")
        if "--godot-only" in args:
            assert all((target / name).is_file() for name in ("world.tscn", "world.gd", "library.glb"))
        return
    if "--device" in args:
        view = reply["full"]["preview"] if args[0] == "world" else reply["image"]
        info = view["renderer"]
        assert info["requested"]=="auto"
        assert info["device"]=="gpu" or (info["device"]=="cpu" and info["fallback"])
    if "examples/sun-compass.json" in args:
        caustics = reply["image"]["renderer"]["caustics"]
        assert caustics["emitted"] == 320 * 320 * 20
        assert caustics["deposited"] > 0
    if "-m" in args:
        assert reply == {"g": 1, "t": 256}[args[args.index("-m") + 1]]
    if args[0] == "agent":
        assert reply["ok"] and reply["stop"] == "solved" and not reply["open"]
        if args[1].endswith("abstand.json"):
            assert reply["got"] == [0.03, 0.0]
    if "--plan" in args:
        assert reply == read(root / "examples/lochplatte.json")
    if "-o" not in args:
        return
    target = root / args[args.index("-o") + 1]
    if args[0] == "game":
        assert reply["ok"] and reply["v"] == 1
        report = read(target / "asset.json")
        assert report["levels"] == reply["levels"]
        for level in reply["levels"]:
            assert level["ok"] and level["triangles"] <= level["cap"]
            assert (target / level["file"]).stat().st_size == level["file_bytes"]
        if "examples/handwagen.theo" in args:
            assert [level["triangles"] for level in reply["levels"]] == [7524, 5000, 2000]
            assert all(len(level["parts"]) == 106 for level in reply["levels"])
        if "--godot" in args:
            assert (target / "asset.tscn").is_file()
    elif args[0] == "generate":
        assert reply == read(target / "generated.json")
        assert len(read(target / "model.json")["parts"]) == reply["parts"]
        assert (target / "preview.png").read_bytes().startswith(b"\x89PNG")
    elif args[0] == "world":
        assert read(target / "world.json")["full"] == reply["full"]
        full = reply["full"]
        assert full["instances"] == {"forest.json": 271, "hamlet.json": 779,
                                     "scale.json": 50000, "brook.json": 1599}[Path(args[1]).name]
        for name in ("world.glb", "view.glb"):
            assert (target / name).read_bytes()[:4] == b"glTF"
        if "--preview" in args:
            expected = {"hamlet.json": (890400, 45472), "brook.json": (912580, 63436)}
            assert (full["triangles"], full["resources"]["stored_triangles"]) == expected[Path(args[1]).name]
            for name in ("world.png", "view.png"):
                assert (target / name).read_bytes().startswith(b"\x89PNG")
        if "--godot" in args:
            assert (target / "world.tscn").is_file()
    else:
        body = target.read_bytes()
        assert body
        if target.suffix == ".png":
            assert body.startswith(b"\x89PNG")
        if target.suffix == ".glb":
            assert body[:4] == b"glTF"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo", type=Path)
    exe = parser.parse_args().theo.resolve(strict=True)
    total = 0
    docs = {}
    groups = {**COMMANDS}
    german = {"README.de.md": "README.md", "docs/rundgang.md": "docs/tour.md"}
    groups.update((page, COMMANDS[source]) for page, source in german.items())
    for guide, expected in groups.items():
        doc = (ROOT / guide).read_text(encoding="utf-8")
        commands = [s for s in doc.splitlines() if s.startswith("theo ")]
        assert commands == expected, (guide, commands)
        docs[guide] = len(commands)
        # Both language editions contain the same examples.
        if guide in german:
            continue
        with tempfile.TemporaryDirectory(prefix="theo-examples-") as tmp:
            root = Path(tmp)
            shutil.copytree(ROOT / "examples", root / "examples")
            for name, text in SCRIPTS.get(guide, {}).items():
                (root / name).write_text(text, encoding="utf-8")
            (root / "out/world").mkdir(parents=True)
            for line in expected:
                args = shlex.split(line)[1:]
                verify_result(root, args, invoke(exe, root, args))
                total += 1
            if guide == "docs/profiles.md":
                blocks = re.findall(r"```json\n(.*?)\n```", doc, re.S)
                assert len(blocks) == 1
                reply = invoke(exe, root, ["-s"], blocks[0].encode("utf-8"))
                assert [p["triangles"] for p in reply["parts"]] == [76, 12, 64]
                total += 1
            if guide in ("docs/generate.md", "docs/world.md"):
                blocks = re.findall(r"```json\n(.*?)\n```", doc, re.S)
                assert len(blocks) == 1, guide
                job = json.loads(blocks[0])
                data = json.dumps(job, allow_nan=False).encode()
                if guide == "docs/world.md":
                    reply = invoke(exe, root, ["world", "-", "-o", "sample"], data)
                    assert reply["full"]["instances"] == 45
                else:
                    assert invoke(exe, root, ["generate", "-"], data)["parts"]
                total += 1
    print(json.dumps({"guides": docs, "commands_and_jobs": total}, sort_keys=True))


if __name__ == "__main__":
    main()
