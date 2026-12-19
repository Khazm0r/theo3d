"""Reproducible, local timing of the named 0.5 demo with 2 ortho views."""
from pathlib import Path
import argparse, json, statistics, subprocess, time, hashlib

p = argparse.ArgumentParser()
p.add_argument("exe",type=Path)
p.add_argument("example",type=Path)
p.add_argument("-o",type=Path,required=True)
p.add_argument("-n",type=int,default=21)
a = p.parse_args()
exe=a.exe.resolve()
example=a.example.resolve()
cmd=[exe,"agent",example/"lok.json","-f",example/"werkstatt.theo","--trace","-s"]
def digest(f):
    return hashlib.sha256(f.read_bytes()).hexdigest()
report=dict(version=subprocess.check_output([exe,"--version"]).decode().strip(), exe=digest(exe), files={f:digest(example/f) for f in ["lok.json","werkstatt.theo","lok.look.json"]})
n=a.n
assert n>0 and n%2==1 and report["version"].startswith("theo ") and tuple(map(int,report["version"].split()[1].split("."))) >= (0,5,0)
data=[]
common=None
for i in range(-3 if n>1 else 0,n):
    t=time.perf_counter_ns()
    rec=json.loads(subprocess.check_output(cmd))
    end=time.perf_counter_ns()
    clocks=rec.pop("runtime")
    if common is None: common=rec
    assert common==rec and len(rec["trace"])==5 and rec["ok"] and rec["got"][-1]==239
    assert clocks["measured_ms"] == sorted(clocks["measured_ms"])
    assert len(clocks["measured_ms"])==6 and clocks["measured_ms"][-1]<=clocks["ms"]
    data.append(dict(n=i,process_ns=end-t,**clocks))
    if i%5==0:print(i,clocks["ms"],flush=True)
rows=[r for r in data if r["n"]>=0]
sample=sorted(rows,key=lambda a:a["ms"])[len(rows)//2]
report.update(answer=common,count=n,rows=data,median=sample,total_median_ns=statistics.median(r["process_ns"] for r in rows))
a.o.write_bytes((json.dumps(report,indent=2)+"\n").encode())
print(report["median"],report["total_median_ns"])
