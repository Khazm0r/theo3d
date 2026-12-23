"""Walk to every room of an exported area with a real CharacterBody3D, in an isolated Godot 4 project."""
import argparse
from pathlib import Path
import subprocess
from check import run


def furniture(theo, script, extra):
    """Doors and seats that `furnish` noted in the unpacked script."""
    text = subprocess.run([theo, "script", str(script), "--unpack", *extra], check=True, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8").stdout
    notes = [line.split()[1:] for line in text.splitlines() if line.startswith(("# door ", "# seat "))]
    return [f"{note[0]}={','.join(note[1:])}" for note in notes]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot", help="Path to a Godot console executable")
    parser.add_argument("directory", type=Path, help="Trusted output of --godot-only or --godot-stage. Its world.gd is not run.")
    parser.add_argument("options", nargs="*", help="start=x,y,z goal=x,y,z cell=0.25 for areas without a building, reach=60 for the metres around the start in a landscape")
    parser.add_argument("--script", type=Path, help="The .ths file of the area. Walks to every door and seat of its furnished rooms too.")
    parser.add_argument("--theo", default="theo", help="Path to theo for --script")
    parser.add_argument("--library", type=Path, action="append", default=[], help="Libraries of the script")
    args = parser.parse_args()
    if args.script:
        extra = [word for file in args.library for word in ("--library", str(file))]
        args.options += furniture(args.theo, args.script, extra)
    # Grounds and water bring shaders and textures of their own.
    files = [(p, p.name) for p in sorted(args.directory.iterdir()) if p.is_file()]
    run(args.godot, "area", "walk.gd", files, "THEO_WALK ", args.options)


if __name__ == "__main__":
    main()
