"""Produce a local, replayable Blender Decimate comparison with equal part budgets."""
import argparse
import json
from pathlib import Path
import subprocess
import time
from statistics import median

ROOT=Path(__file__).resolve().parents[2]

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo",type=Path)
    parser.add_argument("-o","--out",required=True,type=Path)
    parser.add_argument("--blender",default="blender")
    parser.add_argument("--resolution",type=int,default=256)
    args=parser.parse_args()
    args.out.mkdir(parents=True,exist_ok=False)
    overall={}
    cases={"cart":(["-f",str(ROOT/"examples/handwagen.theo")],"5000,2000"),
           "sphere":(["s1 32 16"],"240"),"pipe":(["p1 .9 .2 64"],"160")}
    for name,(params,caps) in cases.items():
        folder=args.out/name
        folder.mkdir()
        subprocess.run([args.theo,*params,"-o",folder/"source.glb"],check=True,capture_output=True)
        measurements=[]
        for i in range(6):
            target=folder/("asset" if i==0 else f"run{i}")
            start=time.perf_counter_ns()
            p=subprocess.run([args.theo,"game",*params,"--lod",caps,"--stats","--colliders","0","--resolution",str(args.resolution),"-o",target],capture_output=True,check=True)
            data=json.loads(p.stdout)
            measurements.append(dict(data["time_us"],process=round((time.perf_counter_ns()-start)/1000)))
        script=Path(__file__).with_name("lod_blender.py")
        with (folder/"blender.log").open("w",encoding="utf-8") as log:
            subprocess.run([args.blender,"-b","--factory-startup","--disable-autoexec","--python-exit-code","1","--python",script,"--",folder],
                           check=True,stdout=log,stderr=subprocess.STDOUT,timeout=180)
        outcome=json.loads((folder/"comparison.json").read_bytes())
        outcome.update(theo=data["theo"],theo_us=measurements,median_theo_us={k:median(r[k] for r in measurements[1:]) for k in measurements[0]})
        overall[name]=outcome
        print(name,[(r["cap"],r["theo"]["triangles"],r["blender"]["triangles"]) for r in outcome["levels"]])
    (args.out/"summary.json").write_text(json.dumps(overall,indent=2)+"\n",encoding="utf-8")

if __name__=="__main__":
    main()
