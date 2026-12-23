"""Walk to every room of an exported area with a real CharacterBody3D, in an isolated Godot 4 project."""
import argparse
from pathlib import Path
from check import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot", help="Path to a Godot console executable")
    parser.add_argument("directory", type=Path, help="Trusted output of --godot-only or --godot-stage. Its world.gd is not run.")
    parser.add_argument("options", nargs="*", help="start=x,y,z goal=x,y,z cell=0.25 for areas without a building, reach=60 for the metres around the start in a landscape")
    args = parser.parse_args()
    # Grounds and water bring shaders and textures of their own.
    files = [(p, p.name) for p in sorted(args.directory.iterdir()) if p.is_file()]
    run(args.godot, "area", "walk.gd", files, "THEO_WALK ", args.options)


if __name__ == "__main__":
    main()
