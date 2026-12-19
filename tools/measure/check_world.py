"""Check independent GLB reads, camera selection, placement cost and real imports."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
from statistics import median
import struct
import subprocess
import sys
import tempfile

from read_png import read, error_rgb

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "examples/world"


def load(file):
    return json.loads(file.read_bytes())


def save(path, data):
    path.write_bytes((json.dumps(data, indent=2)+"\n").encode("utf-8"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def glb(path):
    raw = path.read_bytes()
    magic, version, size, n, tag = struct.unpack_from("<4sIII4s", raw)
    assert (magic, version, tag, size) == (b"glTF", 2, b"JSON", len(raw))
    document = json.loads(raw[20:20+n])
    payload = raw[28+n:]
    count, tag = struct.unpack_from("<I4s",raw,20+n)
    assert count == len(payload) and tag == b"BIN\0"
    assert 0 <= count - document["buffers"][0]["byteLength"] < 4
    return document, payload


def index_misses(doc, buf, idx):
    accessor = doc["accessors"][idx]
    data = doc["bufferViews"][accessor["bufferView"]]
    start = data["byteOffset"] + accessor.get("byteOffset", 0)
    elements = struct.iter_unpack({5123:"<H", 5125:"<I"}[accessor["componentType"]],
                                  memoryview(buf)[start:start+data["byteLength"]])
    cache = []
    misses = 0
    count = 0
    for (v,) in elements:
        count += 1
        if v in cache:
            cache.remove(v)
        else:
            misses += 1
        cache.insert(0,v)
        del cache[16:]
    assert count == accessor["count"]
    return misses


def verify(folder):
    data = load(folder / "world.json")
    assert data["written"] and data["ok"]
    prototypes = data["prototypes"]
    levels = {l["name"]:l for p in prototypes for l in p["levels"]}
    transforms = (folder/"placements.bin").read_bytes()
    assert len(transforms) == 20*data["full"]["instances"] == data["stats"]["placement_bytes"]
    assert sum(l["triangles"] for l in levels.values()) == data["stats"]["triangles"]
    library, binary = glb(folder / "library.glb")
    assert len(library["meshes"]) == len(levels)
    for mesh in library["meshes"]:
        level = levels[mesh["name"]]
        misses = 0
        parts = []
        for p in mesh["primitives"]:
            misses += index_misses(library, binary, p["indices"])
            count = library["accessors"][p["indices"]]["count"]
            assert count % 3 == 0
            name = library["materials"][p["material"]]["name"]
            parts.append(dict(material=name, triangles=count//3))
        assert parts == level["surfaces"]
        assert misses == level["lru16_after"] <= level["lru16_before"]
    for key in ["full", "view"]:
        info = data[key]
        doc, _ = glb(folder / info["file"])
        assert len(doc["meshes"]) == info["resources"]["meshes"]
        assigned = {}
        for node in doc["nodes"]:
            if "mesh" not in node:
                continue
            idx = node["extras"]["theo_id"] - 1
            assert idx not in assigned
            assigned[idx] = doc["meshes"][node["mesh"]]["name"]
            x,y,z,yaw,scale = struct.unpack_from("<5f", transforms, idx*20)
            assert max(abs(a-b) for a,b in zip(node["translation"],(x,z,-y))) < 0.0001
            assert all(abs(s-scale) < 1e-6 for s in node["scale"])
            assert abs(node["rotation"][1]-math.sin(math.radians(yaw)/2)) < 1e-6
            assert abs(node["rotation"][3]-math.cos(math.radians(yaw)/2)) < 1e-6
        assert len(assigned) == info["instances"]
        assert sum(levels[name]["triangles"] for name in assigned.values()) == info["triangles"]
        assert sum(levels[m["name"]]["triangles"] for m in doc["meshes"]) == info["resources"]["stored_triangles"]
        assert {m["name"] for m in doc["meshes"]} == set(assigned.values())
        first = 0
        for b in data["batches"]:
            assert b["first"] == first
            p = prototypes[b["prototype"]]
            distance = max(0.,math.dist(b["center"],data["camera"])-b["radius"])
            lod = sum(l["distance"] <= distance for l in p["levels"])-1 if distance < data["far"] else None
            assert b["level"] == lod
            if key == "full":
                lod = 0
            name = None if lod is None else p["levels"][lod]["name"]
            for i in range(first, first+b["count"]):
                assert assigned.get(i) == name
            first += b["count"]
        assert first == data["full"]["instances"]
    return {k:data[k] for k in ("full","view","stats","library")}


def profile(args):
    tool = args.sample.resolve(strict=True)
    job = load(SOURCES / "scale.json")
    stats = []
    for copies in [1, 256, 4096, 16384, 50000, None]:
        runs = []
        for i in range(args.runs+1):
            with tempfile.TemporaryDirectory(prefix="theo_world_") as name:
                root = Path(name)
                path = SOURCES / "hamlet.json"
                if copies:
                    path = root / "in.json"
                    job["scatter"][0]["count"] = copies
                    save(path, job)
                dest = root / "result"
                values = subprocess.check_output([tool,args.theo,"world",path,"--godot","-o",dest])
                micros, peak = map(int, values.split())
                assert micros > 0 and peak > 0
                report = load(dest / "world.json")
                if copies:
                    assert report["full"]["instances"] == copies
                row = [micros, peak]
                if i:
                    assert digest(dest / "world.glb") == expected
                    runs.append(row)
                else:
                    expected = digest(dest / "world.glb")
        stats.append(dict(source="scale" if copies else "hamlet",instances=report["full"]["instances"],
            bytes_glb=report["full"]["file_bytes"],placement_bytes=report["stats"]["placement_bytes"],
            expanded_triangles=report["full"]["triangles"],expanded_geometry_bytes=report["full"]["expanded_geometry_bytes"],
            median_us=median(t for t,_ in runs),median_peak_bytes=median(p for _,p in runs),raw_us_and_bytes=runs))
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo",type=Path)
    parser.add_argument("-o","--out",type=Path,required=True)
    parser.add_argument("--godot")
    parser.add_argument("--node")
    parser.add_argument("--blender")
    parser.add_argument("--sample",type=Path)
    parser.add_argument("--runs",type=int,default=5)
    args = parser.parse_args()
    args.theo = args.theo.resolve(strict=True)
    args.out.mkdir(exist_ok=False,parents=True)
    assert args.runs > 0
    report = {}
    folders = []
    for name in ["forest","hamlet","scale"]:
        dest = args.out / name
        folders.append(dest)
        cmd = [args.theo, "world", SOURCES / (name+".json"), "--godot", "-o"]
        for n in [1,16]:
            path = dest if n==1 else args.out/(name+"-repeat")
            subprocess.run([*cmd,path],check=True,capture_output=True,env={**os.environ,"THEO_JOBS":str(n)})
            hashes = {f.name:digest(f) for f in sorted(path.iterdir())}
            if n==1:
                result = verify(dest)
                result["sha256"] = hashes
            else:
                assert hashes == result["sha256"]
        if args.godot:
            reply = subprocess.check_output([sys.executable,ROOT/"tools/engine/world.py",args.godot,dest])
            result["godot"] = json.loads(reply)
        if args.blender and name=="hamlet":
            for key,extra in [("full", []),("view", ["--view"])]:
                target = args.out/("blender-"+key+".json")
                cmd = [args.blender,"-b","--factory-startup","--disable-autoexec","--python-exit-code","1",
                       "--python",ROOT/"tools/measure/world_blender.py","--",dest,"--report",target,*extra]
                with (args.out/(key+".log")).open("wb") as stream:
                    subprocess.run(cmd,stdout=stream,stderr=subprocess.STDOUT,check=True)
                result[key]["blender"] = load(target)
        print(name,result["full"]["instances"],"->",result["view"]["instances"],flush=True)
        report[name] = result
    if args.node:
        save(args.out/"validator.json",json.loads(subprocess.check_output([args.node,ROOT/"tools/validate/assets.cjs",*folders])))
    if args.sample:
        report["process"] = profile(args)
    # A direct image comparison on fixed rays. No stochastic shadows or tone curve.
    for name in ("hamlet","scale"):
        job = SOURCES/(name+".json")
        target = args.out/(name+"-render")
        studio = load(SOURCES/"morning.json")
        studio.update(size=[640,360],samples=4,denoise=False,bounces=0,**{"pass":"albedo"})
        if name=="scale":
            studio["camera"]["target"] = [0,0,2.1]
        path = args.out / (name+"-albedo.json")
        save(path,studio)
        subprocess.run([args.theo,"world",job,"-o",target,"--look",path,"--preview"],check=True,capture_output=True)
        a,b = (read(target/f) for f in ("world.png","view.png"))
        assert a.width==640 and len(set(a.data))>20
        report[name]["albedo_640"] = error_rgb(a,b)
    save(args.out/"worlds.json",report)
    print("world checks passed")


if __name__=="__main__":
    main()
