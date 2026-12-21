"""Independently inspect UVs, winding, normals, tangent frames and materials in Theo GLBs."""
from pathlib import Path
import argparse
import json
import math
import struct


def glb(file):
    raw=file.read_bytes()
    magic,version,length,jlen,jtag=struct.unpack_from("<4s4I",raw)
    assert (magic,version,length,jtag)==(b"glTF",2,len(raw),0x4e4f534a)
    doc=json.loads(raw[20:20+jlen])
    blen,tag=struct.unpack_from("<II",raw,20+jlen)
    assert tag==0x004e4942
    blob=raw[28+jlen:]
    assert len(blob)==blen
    return doc,blob


def accessor(doc,blob,index):
    a=doc["accessors"][index]
    view=doc["bufferViews"][a["bufferView"]]
    size={"SCALAR":1,"VEC3":3,"VEC2":2,"VEC4":4}[a["type"]]
    fmt="<"+str(size)+{5123:"H",5125:"I",5126:"f"}[a["componentType"]]
    stride=view.get("byteStride",struct.calcsize(fmt))
    off=view.get("byteOffset",0)+a.get("byteOffset",0)
    return [struct.unpack_from(fmt,blob,off+i*stride) for i in range(a["count"])]


def sub(x,y):
    return tuple(a-b for a,b in zip(x,y))


def dot(x,y):
    return sum(a*b for a,b in zip(x,y))


def cross(x,y):
    return tuple(x[i-2]*y[i-1]-x[i-1]*y[i-2] for i in range(3))


def area(a,b,c):
    return (b[0]-a[0])*(c[1]-a[1])-(c[0]-a[0])*(b[1]-a[1])


def separate(a,b):
    # The vertices are binary32. All ordinary orientation tests on UVs are
    # performed in binary64, including coincident and reversed shared edges.
    for i,p in enumerate(a):
        q=a[(i+1)%3]
        if all(area(p,q,w)<=0 for w in b):
            return True
    return False


def no_intersections(tris):
    events=[]
    for i,t in enumerate(tris):
        xs,ys=zip(*t)
        events.append((min(xs),max(xs),min(ys),max(ys),i))
    active=[]
    tested=0
    for lo,hi,bottom,top,i in sorted(events):
        active=[e for e in active if e[0]>lo]
        for _,b,t,j in active:
            if b<top and t>bottom:
                tested+=1
                assert separate(tris[j],tris[i]) or separate(tris[i],tris[j]),(j,i,tris[j],tris[i])
        active.append((hi,bottom,top,i))
    return tested


def check(folder,level):
    doc,blob=glb(folder/level["file"])
    assert "cameras" not in doc
    atlas=level["atlas"]
    assert len(doc["meshes"])==level["unique_meshes"]
    assert len(doc["nodes"])==len(level["parts"])
    assert len(doc.get("images",[]))==level["images"]
    assert [m["name"] for m in doc["materials"]]==level["materials"]
    for node,p in zip(doc["nodes"],level["parts"]):
        assert node["mesh"]==p["mesh"] and node["name"]==p["id"]
        assert doc["meshes"][node["mesh"]]["primitives"][0]["material"]==p["material"]
    regions=[]
    points=0
    if atlas:
        normal=level.get("normal_map")
        assert level["images"]==(2 if normal else 1)
        if normal:
            assert normal["tested"]==normal["hits"]+normal["missed"] and normal["tested"]>0
            assert normal["size"]==atlas["size"] and normal["encoding"]=="linear_rgb8"
            assert normal["space"]=="tangent" and normal["green"]=="+Y"
            t=doc["textures"][1]
            v=doc["bufferViews"][doc["images"][t["source"]]["bufferView"]]
            data=blob[v["byteOffset"]:v["byteOffset"]+v["byteLength"]]
            assert data==(folder/normal["file"]).read_bytes() and len(data)==normal["bytes"]
            assert struct.unpack_from(">2I2B",data,16)==(atlas["size"],atlas["size"],8,2)
            offset=8
            while offset+12<=len(data):
                length,tag=struct.unpack_from(">I4s",data,offset)
                assert tag not in (b"sRGB",b"iCCP",b"gAMA")
                offset+=length+12
            assert offset==len(data)
            for mat in doc["materials"]:
                assert mat["normalTexture"]=={"index":1}
                assert mat["pbrMetallicRoughness"]["baseColorTexture"]=={"index":0}
        view=doc["bufferViews"][doc["images"][0]["bufferView"]]
        image=blob[view["byteOffset"]:view["byteOffset"]+view["byteLength"]]
        assert image==(folder/atlas["file"]).read_bytes()
        assert struct.unpack_from(">2I",image,16)==(atlas["size"],atlas["size"])
    triangles=0
    for mesh in doc["meshes"]:
        prim,=mesh["primitives"]
        attrs={k:accessor(doc,blob,v) for k,v in prim["attributes"].items()}
        pos=attrs["POSITION"]
        normals=attrs["NORMAL"]
        points+=len(pos)
        assert all(len(a)==len(pos) for a in attrs.values())
        indices=[v[0] for v in accessor(doc,blob,prim["indices"])]
        assert len(indices)%3==0 and set(indices)==set(range(len(pos)))
        triangles+=len(indices)//3
        material=doc["materials"][prim["material"]]["pbrMetallicRoughness"]
        assert 0<=material["metallicFactor"]<=1 and 0<=material["roughnessFactor"]<=1
        assert ("baseColorTexture" in material)==("TEXCOORD_0" in attrs)
        for n in normals:
            assert abs(dot(n,n)-1)<1e-5
        if not atlas:
            continue
        uv=attrs["TEXCOORD_0"]
        tangents=attrs["TANGENT"]
        margin=(atlas["padding"]+.499)/atlas["size"]
        for n,t,p in zip(normals,tangents,uv):
            assert all(margin<=x<=1-margin for x in p)
            assert abs(dot(t[:3],t[:3])-1)<1e-5 and abs(dot(t[:3],n))<1e-5 and abs(t[3])==1
        for offset in range(0,len(indices),3):
            i,j,k=indices[offset:offset+3]
            a,b,c=uv[i],uv[j],uv[k]
            d=area(a,b,c)
            assert d!=0 and math.isfinite(d)
            regions.append((a,b,c) if d>0 else (a,c,b))
            e1,e2=sub(pos[j],pos[i]),sub(pos[k],pos[i])
            face=cross(e1,e2)
            for vertex in (i,j,k):
                n=normals[vertex]
                t=tangents[vertex]
                assert dot(n,face)>0
                assert d*t[3]>0
                du=tuple((u*(c[1]-a[1])-v*(b[1]-a[1]))/d for u,v in zip(e1,e2))
                assert dot(t[:3],du)>0
    assert points==level["stored_vertices"]
    pairs=no_intersections(regions)
    if atlas:
        total=math.fsum(area(*tri) for tri in regions)/2
        assert abs(total-atlas["uv_area"])<1e-8 and 0<total<1
        assert sum(area(*t)*0.5*atlas["size"]**2<1. for t in regions)==atlas["subpixel_triangles"]
    return dict(level=level["level"],vertices=points,triangles=triangles,atlas_faces=len(regions),
                overlap_pairs_tested=pairs,materials=len(doc["materials"]),images=level["images"])


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets",nargs="+",type=Path)
    args=parser.parse_args()
    reports=[]
    for folder in args.assets:
        data=json.loads((folder/"asset.json").read_bytes())
        reports.append([check(folder,level) for level in data["levels"]])
    print(json.dumps({"tested":sum(map(len,reports)),"results":reports},indent=2))


if __name__=="__main__":
    main()
