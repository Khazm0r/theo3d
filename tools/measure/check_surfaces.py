"""Exercise game surface choices and check the emitted files with independent attribute readers."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[2]


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo",type=Path)
    parser.add_argument("-o","--out",required=True,type=Path)
    parser.add_argument("--blender")
    parser.add_argument("--godot")
    parser.add_argument("--node")
    args=parser.parse_args()
    args.out.mkdir(parents=True,exist_ok=False)
    exe=args.theo.resolve(strict=True)
    cart=["-f",ROOT/"examples/handwagen.theo","--look",ROOT/"examples/looks/handwagen.json","--lod","5000,2000","--distances","8,25"]
    cases={
        "cart":[*cart],
        "tiles":[*cart,"--texture-size","128"],
        "atlas":[*cart,"--atlas","512"],
        "dense":[*cart,"--atlas","1024"],
        "cube":["b!3@x2","--atlas","64"],
        "sphere":["s1 32 16","--atlas","256","--lod","240"],
        "sleeve":["p1 .9 .2 64","--atlas","256","--lod","160"],
        "torus":["t.8 .2 36 8","--atlas","256"],
        "mirror":["s1 16 8@x2~x","--look",ROOT/"examples/game/stone.json","--atlas","256","--lod","320"],
        "cavity":["s2 16 8;s1 16 8;-","--atlas","256","--lod","360"],
    }
    out=args.out
    rows={}
    folders=[]
    for name,options in cases.items():
        dest=out/name
        folders.append(dest)
        result=subprocess.run([exe,"game",*options,"--resolution","256","--godot","-o",dest],capture_output=True)
        assert not result.returncode,(name,result.stdout[:320],result.stderr[:320])
        reply=json.loads(result.stdout)
        assert reply["ok"] and reply==json.loads((dest/"asset.json").read_bytes())
        rows[name]=[]
        for level in reply["levels"]:
            keep={k:v for k,v in level.items() if k not in ("parts","views","constrained")}
            keep["sha256"]=hashlib.sha256((dest/level["file"]).read_bytes()).hexdigest()
            rows[name].append(keep)
    (out/"surfaces.json").write_text(json.dumps(rows,indent=2)+"\n",encoding="utf-8")
    def record(file,command):
        data=subprocess.check_output(command)
        json.loads(data)
        (out/file).write_bytes(data)
    record("attributes.json",[sys.executable,ROOT/"tools/validate/attributes.py",*folders])
    if args.node:
        record("validator.json",[args.node,ROOT/"tools/validate/assets.cjs",*folders])
    if args.blender:
        with (out/"blender.log").open("w",encoding="utf-8") as log:
            subprocess.run([args.blender,"-b","--factory-startup","--disable-autoexec","--python-exit-code","1",
                "--python",ROOT/"tools/measure/surface_blender.py","--",out/"blender.json",out/"cart",out/"tiles",out/"atlas",out/"dense"],stdout=log,stderr=subprocess.STDOUT,check=True,timeout=240)
    if args.godot:
        record("godot.json",[sys.executable,ROOT/"tools/engine/check.py",args.godot,out/"atlas"])
    print("checked",len(cases),"assets",sum(map(len,rows.values())),"levels")

if __name__=="__main__":
    main()
