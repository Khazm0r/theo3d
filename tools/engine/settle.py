"""Run an exported area with its own scripts in Godot, without a screen. Fails on any script error."""
import argparse
from pathlib import Path

from check import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot")
    parser.add_argument("directory", type=Path, help="Trusted output of --godot-only")
    args = parser.parse_args()
    files = [(p, p.name) for p in sorted(args.directory.iterdir()) if p.is_file()]
    run(args.godot, "area", "settle.gd", files, "THEO_SETTLE ")


if __name__ == "__main__":
    main()
