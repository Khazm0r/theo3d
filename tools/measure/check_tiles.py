"""Cross-check neighbour vertices and heights on an 8 x 8 field at all three LODs."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import argparse
import json
import os
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/"tools/validate"))
from attributes import glb,accessor


def borders(path):
    doc,blob=glb(path)
    primitive=doc["meshes"][0]["primitives"][0]
    points=set(accessor(doc,blob,primitive["attributes"]["POSITION"]))
    x0,x1=min(p[0] for p in points),max(p[0] for p in points)
    z0,z1=min(p[2] for p in points),max(p[2] for p in points)
    return [frozenset(p for p in points if p[i]==k) for i,k in ((0,x0),(0,x1),(2,z1),(2,z0))]


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo",type=Path)
    parser.add_argument("--workers",type=int,default=8)
    args=parser.parse_args()
    exe=args.theo.resolve(strict=True)
    tiles=[(x,y) for x in range(-4,4) for y in range(-4,4)]
    def test(tile):
        recipe=json.loads((ROOT/"examples/generate/terrain.json").read_bytes())
        recipe["make"]["terrain"]["tile"]=tile
        with tempfile.TemporaryDirectory() as name:
            folder=Path(name)/"mesh"
            result=subprocess.run([exe,"game","--recipe","-","--lod","1000,600","--resolution","64","-o",folder],
                    input=json.dumps(recipe).encode(),capture_output=True,env={**os.environ,"THEO_JOBS":"1"})
            assert result.returncode==0,(tile,result.stdout[:250])
            levels=json.loads(result.stdout)["levels"]
            assert [r["triangles"] for r in levels]==[1440,1000,600]
            edges=[borders(folder/row["file"]) for row in levels]
            assert edges[0]==edges[1]==edges[2]
            assert all(len(e)==50 for e in edges[0])
            return edges[0]
    with ThreadPoolExecutor(args.workers) as pool:
        results=dict(zip(tiles,pool.map(test,tiles)))
    links=0
    for (x,y),edges in results.items():
        for other,i,j in [((x+1,y),1,0),((x,y+1),3,2)]:
            if other in results:
                assert edges[i]==results[other][j],(x,y,other)
                links+=1
    print(json.dumps({"tiles":len(results),"levels":[1440,1000,600],"shared_edges":links,"positions_per_edge":50,"mismatches":0}))


if __name__=="__main__":
    main()
