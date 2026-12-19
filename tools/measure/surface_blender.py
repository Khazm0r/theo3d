"""Blender background QA on actual re-imported material nodes and UV loops."""
from pathlib import Path
import json
import math
import sys
import bpy
from mathutils import Vector

sys.path.insert(0,str(Path(__file__).resolve().parent))
from check_v04_import import decoded, bilinear, srgb


def read(folder,level):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    file=folder/level["file"]
    assert "FINISHED" in bpy.ops.import_scene.gltf(filepath=str(file))
    parts={}
    images={}
    for o in bpy.context.scene.objects:
        if o.type!="MESH":
            continue
        mesh=o.data
        mat=o.active_material
        shader,=[n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED"]
        pbr=(mat.name,shader.inputs["Metallic"].default_value,shader.inputs["Roughness"].default_value)
        base=shader.inputs["Base Color"]
        if base.is_linked:
            node,=[n for n in mat.node_tree.nodes if n.type=="TEX_IMAGE"]
            assert node.image.colorspace_settings.name=="sRGB"
            if node.image.name not in images:
                images[node.image.name]=decoded(node.image)
            texture=images[node.image.name]
            uvs=mesh.uv_layers.active.uv
        else:
            texture=None
            plain=srgb(base.default_value[:3])
        if level["atlas"]:
            assert texture and all(0<=coord<=1 for uv in uvs for coord in uv.vector)
            mesh.calc_tangents()
            assert all(abs(loop.tangent.length-1)<1e-4 for loop in mesh.loops)
        samples=[]
        for t in mesh.loop_triangles:
            tri=[o.matrix_world@mesh.vertices[i].co for i in t.vertices]
            color=plain if not texture else bilinear(texture,sum((uvs[i].vector for i in t.loops),Vector((0.,0.)))/3.)
            samples.append((tri,color,t.area))
        parts[o.name]=(pbr,samples)
    assert len(parts)==len(level["parts"]) and len(images)==level["images"]
    return parts


def compare(original,changed):
    assert original.keys()==changed.keys()
    area=sq=0.
    worst=0
    count=0
    for name,(pbr,expected) in original.items():
        new,current=changed[name]
        assert pbr==new and len(expected)==len(current)
        for (tri,a,weight),(points,b,_) in zip(expected,current):
            assert all((u-v).length<1e-6 for u,v in zip(tri,points))
            for x,y in zip(a,b):
                sq+=weight*((x-y)/255.)**2
                area+=weight
                worst=max(worst,abs(x-y))
            count+=1
    return dict(triangles=count,parts=len(changed),centroid_rmse=math.sqrt(sq/area),max_byte_error=worst)


def main():
    report,original,*tests=map(lambda arg:Path(arg).resolve(),sys.argv[sys.argv.index("--")+1:])
    def levels(folder):
        return json.loads((folder/"asset.json").read_bytes())["levels"]
    sources=levels(original)
    rows=[]
    for i,level in enumerate(sources):
        ref=read(original,level)
        for j,folder in enumerate(tests):
            target=levels(folder)[i]
            result=compare(ref,read(folder,target))
            assert result["centroid_rmse"]<=0.1
            rows.append(dict(level=i,sample=j,images=target["images"],atlas=bool(target["atlas"]),**result))
    report.write_text(json.dumps({"blender":bpy.app.version_string,"checks":rows},indent=2)+"\n",encoding="utf-8")
    print("THEO_SURFACES",len(rows))

if __name__=="__main__":
    main()
