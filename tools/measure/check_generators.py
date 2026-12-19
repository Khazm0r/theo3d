"""Exercise the seed families, tile boundaries, GLB files and optional engine probes."""
from pathlib import Path
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[2]
EXAMPLES=ROOT/"examples/generate"


def variants():
    for path in sorted(EXAMPLES.glob("*.json")):
        recipe=json.loads(path.read_bytes())
        kind=next(iter(recipe["make"]))
        for i in range(32):
            item=dict(recipe["make"][kind])
            seed=[0,5,21,2**32-1][i%4]^((i*0x7f4a7c15)&0xffffffff)
            if kind=="pine":
                item.update(tiers=i%7+3,height=[.3,1.732,60.,3.][i%4])
            if kind=="oak":
                item.update(branches=i%12+3,height=[.3,1.732,45.,3.][i%4])
            if kind=="grass":
                item.update(blades=[3,7,43,96][i%4],height=[.04,3.,.24][i%3])
            if kind=="rock":
                item.update(size=[.05,80.,3.,1.][i%4])
            if kind=="terrain":
                item.update(tile=[i-12,7-i],size=[.5,8,256][i%3],cells=[2,5,18,49][i%4],relief=[.45,7.,238.][i%3],plaza=0)
            if kind=="building":
                span=[1,4,30][i%3]
                item.update(span=span,height=[.42,1.4,.85][i%3]*span,thickness=span*[.04,.22,.11][i%3])
            yield path.stem,dict(v=1,seed=seed,make={kind:item})


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo",type=Path)
    parser.add_argument("-o","--out",required=True,type=Path)
    parser.add_argument("--godot")
    parser.add_argument("--node")
    parser.add_argument("--workers",type=int,default=8)
    args=parser.parse_args()
    args.out.mkdir(parents=True,exist_ok=False)
    exe=args.theo.resolve(strict=True)
    def generate(case):
        name,recipe=case
        job=json.dumps(recipe).encode()
        response=subprocess.run([exe,"generate","-"],input=job,capture_output=True,env={**os.environ,"THEO_JOBS":"1"})
        assert response.returncode==0,(name,recipe,response.stdout[:200])
        doc=json.loads(response.stdout)
        assert doc["v"]==1 and 1<=len(doc["parts"])<=256
        return name,hashlib.sha256(response.stdout).hexdigest()
    with ThreadPoolExecutor(args.workers) as pool:
        results=list(pool.map(generate,variants()))
    totals={}
    for name,digest in results:
        totals.setdefault(name,set()).add(digest)
    report=dict(jobs=len(results),unique_sources={k:len(v) for k,v in totals.items()},assets={})
    out=args.out
    limits=dict(pine="800,480",snow="1200,680",oak="1600,1000",maple="1800,1100",terrain="1000,600",rock="300,220",grass="840")
    folders=[]
    for path in sorted(EXAMPLES.glob("*.json")):
        name=path.stem
        dest=out/name
        options=["--lod",limits[name]] if name in limits else []
        cmd=[exe,"game","--recipe",path,"--godot","--resolution","192",*options,"-o",dest]
        p=subprocess.run(cmd,capture_output=True)
        assert p.returncode==0,(name,p.returncode,p.stdout[-400:])
        data=json.loads(p.stdout)
        assert data["written"] and data["ok"]
        info=json.loads((dest/"generated.json").read_bytes())
        assert len(json.loads((dest/"model.json").read_bytes())["parts"])==data["parts"]
        assert info["seed"]==data["generated"]["seed"]
        report["assets"][name]=dict(parts=data["parts"],triangles=[l["triangles"] for l in data["levels"]],
            worst_loss=max(l["worst_loss"] for l in data["levels"]),collision=data["collision"]["type"],
            source_sha256=hashlib.sha256((dest/"model.json").read_bytes()).hexdigest())
        folders.append(dest)
    def save(name,data):
        (out/name).write_text(json.dumps(data,indent=2)+"\n",encoding="utf-8")
    if args.node:
        save("validator.json",json.loads(subprocess.check_output([args.node,ROOT/"tools/validate/assets.cjs",*folders])))
    if args.godot:
        report["godot"]={}
        for name in ("terrain","gate","pine","house"):
            reply=subprocess.check_output([sys.executable,ROOT/"tools/engine/check.py",args.godot,out/name])
            report["godot"][name]=json.loads(reply)
    save("generators.json",report)
    print("verified",len(results),"seeded jobs and",len(folders),"export directories")


if __name__=="__main__":
    main()
