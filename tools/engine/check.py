"""Exercise an actual Godot project import and a scene instance, offline."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

def run(godot, folder, probe, files, marker, options=()):
    with tempfile.TemporaryDirectory(prefix="theo_import_") as name:
        project = Path(name)
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Theo import check"\n'
            '[rendering]\nrenderer/rendering_method="gl_compatibility"\n', encoding="utf-8")
        target = project / "models" / folder
        target.mkdir(parents=True)
        for src, dst in files:
            dest = target / dst
            dest.parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(src, dest)
        shutil.copyfile(Path(__file__).with_name(probe), project / "check.gd")
        env = os.environ.copy()
        env.update({k: name for k in ("APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")})
        for i, args in enumerate([["--import"], ["--script", "res://check.gd", *(["--", *options] if options else [])]]):
            result = subprocess.run([godot, "--headless", "--path", name, "--log-file", str(project / f"run{i}.log"), *args],
                                    env=env, text=True, encoding="utf-8", errors="replace", timeout=180, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            text = result.stdout
            if result.returncode or "ERROR:" in text or "SCRIPT ERROR" in text or (i and marker not in text):
                raise SystemExit(text[-5000:] + f"\nGodot stage {i} failed ({result.returncode})")
        answer=json.loads(text.split(marker)[-1].splitlines()[0])
        if "THEO_GROUND " in text:
            answer["terrain_rays"]=json.loads(text.split("THEO_GROUND ")[-1].splitlines()[0])
        if "THEO_GATE " in text:
            answer["gate_rays"]=json.loads(text.split("THEO_GATE ")[-1].splitlines()[0])
        if answer["failed"]:
            raise SystemExit(text)
        print(json.dumps(answer,sort_keys=True))

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("godot")
    parser.add_argument("asset",type=Path)
    args=parser.parse_args()
    base=args.asset
    data=json.loads((base/"asset.json").read_text(encoding="utf-8"))
    files=["asset.tscn","lod.gd","asset.json"]+[f"lod{i}.glb" for i in range(len(data["levels"]))]
    if data["collision"]:
        files.append("heightmap.json" if data["collision"]["type"]=="heightmap" else "collision.glb")
    run(args.godot,"asset","asset.gd",[(base/f,f) for f in files],"THEO_IMPORT ")

if __name__=="__main__":
    main()
