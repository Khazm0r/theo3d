"""Check the marks of an exported area in Godot and let a capsule walk its routes, without a screen."""
import argparse
from pathlib import Path

from check import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot")
    parser.add_argument("directory", type=Path, help="Trusted output of --godot-only")
    args = parser.parse_args()
    files = [(p, p.name) for p in sorted(args.directory.iterdir()) if p.is_file()]
    script = Path(__file__).resolve().parents[2] / "examples" / "godot" / "patrol.gd"
    run(args.godot, "area", "marks.gd", [*files, (script, script.name)], "THEO_MARKS ")


if __name__ == "__main__":
    main()
