"""Check a trusted three-file --godot-stage handoff in an isolated Godot 4 project."""
import argparse
import json
from pathlib import Path
from check import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot", help="Path to a Godot console executable")
    parser.add_argument("directory", type=Path, help="Trusted Theo stage. Its world.gd will run.")
    parser.add_argument("review", type=Path, help="review.json from the same full source, without --draft or look overrides")
    args = parser.parse_args()
    data = json.loads(args.review.read_text(encoding="utf-8-sig"))
    if data.get("kind") != "review" or data.get("draft") is not False:
        parser.error("Provide a full review.json")
    files = ("library.glb", "world.tscn", "world.gd")
    sources = [(args.directory / name, name) for name in files]
    run(args.godot, "area", "area.gd", [*sources, (args.review, "review.json")], "THEO_AREA ")


if __name__ == "__main__":
    main()
