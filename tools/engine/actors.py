"""Check a trusted Godot handoff with figures from Anima in an isolated project."""
import argparse
from pathlib import Path
from check import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot", help="Path to a Godot 4 console executable, official or your own build")
    parser.add_argument("directory", type=Path, help="Trusted output of theo script --godot-only or --godot-stage. Its scripts will run.")
    args = parser.parse_args()
    files = ("world.tscn", "world.gd", "library.glb", "actors.glb", "actors.gd")
    run(args.godot, "scene", "actors.gd", [(args.directory / name, name) for name in files], "THEO_ACTORS ")


if __name__ == "__main__":
    main()
