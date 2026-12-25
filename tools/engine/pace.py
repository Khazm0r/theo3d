"""Fly through an exported area and measure its frames, in an isolated Godot 4 project."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot", help="Path to a Godot console executable. A small window opens.")
    parser.add_argument("directory", type=Path, help="Trusted output of --godot-only")
    parser.add_argument("options", nargs="*", help="size=1920x1080 step=0.2 for the metres per frame, picture=FILE.png, set=NAME:0 for a switch of world.gd, compare=1 to look for things hidden by mistake")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="theo_pace_", ignore_cleanup_errors=True) as name:
        project = Path(name)
        shutil.copytree(args.directory, project / "models/area")
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Theo pace"\n[display]\n'
            "window/size/viewport_width=320\nwindow/size/viewport_height=180\nwindow/vsync/vsync_mode=0\nwindow/size/no_focus=true\n"
            '[rendering]\nocclusion_culling/use_occlusion_culling=true\n', encoding="utf-8")
        shutil.copyfile(Path(__file__).with_name("pace.gd"), project / "pace.gd")
        env = os.environ.copy()
        env.update({k: name for k in ("APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")})
        for step in (["--headless", "--import"], ["--script", "res://pace.gd", "--", *args.options]):
            run = subprocess.run([args.godot, "--path", name, *step], env=env, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, timeout=600)
            text = run.stdout.decode("utf-8", "replace")
            if run.returncode or "SCRIPT ERROR" in text:
                raise SystemExit(text[-4000:])
        print(text.split("THEO_PACE ")[-1].splitlines()[0])


if __name__ == "__main__":
    main()
