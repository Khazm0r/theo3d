"""Check real Godot PackedScene, MultiMesh batches and collision resources."""
from pathlib import Path
import argparse
from check import run

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot")
    parser.add_argument("directory",type=Path)
    args = parser.parse_args()
    files = ("library.glb", "world.tscn", "world.gd", "world.json", "placements.bin")
    run(args.godot, "hamlet", "world.gd", [(args.directory/f,f) for f in files], "THEO_WORLD ")

if __name__ == "__main__":
    main()
