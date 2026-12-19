"""Report process startup separately. No modeling work is included."""
from argparse import ArgumentParser
import json
from statistics import median
import subprocess
from time import perf_counter_ns

def main():
    parser=ArgumentParser(description=__doc__)
    parser.add_argument("theo")
    parser.add_argument("--blender",default="blender")
    args=parser.parse_args()
    tasks={"theo_version":[args.theo,"--version"],"blender_empty":[args.blender,"-b","--factory-startup","--disable-autoexec","--python-exit-code","1","--python-expr","print('ready')"]}
    rows={k:[] for k in tasks}
    for i in range(7):
        order=list(tasks)
        if i%2:order.reverse()
        for key in order:
            start=perf_counter_ns()
            subprocess.run(tasks[key],capture_output=True,check=True,timeout=60)
            rows[key].append(round((perf_counter_ns()-start)/1000))
    print(json.dumps({"unit":"us","process":rows,"median":{k:median(v) for k,v in rows.items()}},indent=2))

if __name__=="__main__":
    main()
