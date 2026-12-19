"""Run in Blender, in background with a fresh factory scene.

Compare exported GLBs with the same four orthographic cameras. No third-party
code is loaded from the GLBs. Blender does not need to be on the main path.
"""
from pathlib import Path
from statistics import median
import json
import sys
import time
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def now():
    return time.perf_counter_ns() / 1000


def load(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    start = now()
    assert "FINISHED" in bpy.ops.import_scene.gltf(filepath=str(path), merge_vertices=False)
    meshes = {o.name: o for o in bpy.context.scene.objects if o.type == "MESH"}
    return meshes, now() - start


def evaluate(objects, target):
    start = now()
    for name, obj in objects.items():
        total = len(obj.data.polygons)
        assert all(len(p.vertices) == 3 for p in obj.data.polygons)
        if total > target[name]:
            modifier = obj.modifiers.new(name="budget", type="DECIMATE")
            modifier.decimate_type = 'COLLAPSE'
            modifier.use_collapse_triangulate = True
            modifier.ratio = min((target[name] + .125) / total, 1)
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    count = sum(len(o.evaluated_get(graph).data.polygons) for o in objects.values())
    return now() - start, count


def simplify(folder, source, details):
    meshes, import_us = load(source)
    target = {p["id"]: p["triangles"] for p in details["parts"]}
    assert set(meshes) == set(target), (list(meshes)[:2], list(target)[:2])
    measurements = []
    for _ in range(6):
        elapsed, count = evaluate(meshes, target)
        measurements.append(round(elapsed))
        if len(measurements) < 6:
            for obj in meshes.values():
                obj.modifiers.clear()
            bpy.context.view_layer.update()
    file = folder / ("blender_" + details["file"])
    start = now()
    assert "FINISHED" in bpy.ops.export_scene.gltf(filepath=str(file), export_format="GLB",
            export_apply=True, export_animations=False, export_cameras=False, export_lights=False)
    export_us = now() - start
    return file, {"decimate_us": measurements, "median_warm_us": median(measurements[1:]),
                  "import_us": round(import_us), "export_us": round(export_us), "measured_triangles": count}


def bounds(points):
    return [Vector(f(p[i] for p in points) for i in range(3)) for f in (min, max)]


def read_geometry(path):
    meshes, _ = load(path)
    vertices = []
    faces = []
    parts = {}
    textures = set()
    for name, obj in meshes.items():
        points = [obj.matrix_world @ v.co for v in obj.data.vertices]
        offset = len(vertices)
        vertices.extend(points)
        volume = 0.
        count = 0
        for tri in obj.data.loop_triangles:
            a, b, c = (points[i] for i in tri.vertices)
            volume += a.dot(b.cross(c)) / 6.
            faces.append(tuple(offset + i for i in tri.vertices))
            count += 1
        parts[name] = (count, bounds(points), volume)
        for material in obj.data.materials:
            if material and material.node_tree:
                textures.update(n.image.name for n in material.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image)
    return vertices, faces, parts, len(textures)


def frames(points, resolution):
    lo, hi = bounds(points)
    center = (hi + lo) / 2
    distance = 2 * (hi - lo).length
    for name, view in [("front",(0,-1,0)),("right",(1,0,0)),("top",(0,0,1)),("iso",(-.58,-1,.87))]:
        back = Vector(view).normalized()
        right = Vector((0,1,0) if name=="top" else (0,0,1)).cross(back).normalized()
        up = back.cross(right)
        half = max(max(abs((p-center).dot(right)),abs((p-center).dot(up))) for p in points) * 1.13
        delta = 2 * half / resolution
        base = center + distance * back - (right + up) * (half - 0.5 * delta)
        yield name, base, -back, right * delta, up * delta


def masks(geometry, views, resolution):
    tree = BVHTree.FromPolygons(*geometry[:2], all_triangles=True)
    result = {}
    for name, origin, ray, dx, dy in views:
        ids = set()
        for row in range(resolution):
            left = origin + dy * row
            for col in range(resolution):
                if tree.ray_cast(left + dx * col, ray)[0] is not None:
                    ids.add(row * resolution + col)
        result[name] = ids
    return result


def compare(path, base, reference, views, resolution, level):
    g = read_geometry(path)
    data = masks(g, views, resolution)
    loss = {key: len(bits ^ reference[key]) / max(1,len(bits | reference[key])) for key,bits in data.items()}
    offsets = []
    changes = []
    goals = {p["id"]:p["triangles"] for p in level["parts"]}
    for name, (_, box, vol) in g[2].items():
        _, before, volume = base[2][name]
        offsets.extend(abs(a[i] - b[i]) for a,b in zip(before,box) for i in range(3))
        changes.append(abs(vol / volume - 1))
    return {"bytes":path.stat().st_size,"triangles":len(g[1]),"parts":len(g[2]),"images":g[3],
            "names_match":set(g[2])==set(base[2]), "per_part_target_hits":sum(t==goals[k] for k,(t,_,_) in g[2].items()),
            "max_side_displacement_m":max(offsets), "max_volume_change":max(changes),
            "silhouettes":loss,"worst_loss":max(loss.values())}


def main():
    folder = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
    source = folder / "source.glb"
    asset = folder / "asset"
    report = json.loads((asset / "asset.json").read_bytes())
    resolution = report["limits"]["resolution"]
    levels = report["levels"]
    base = read_geometry(source)
    assert len(base[1]) == levels[0]["triangles"]
    views = list(frames(base[0],resolution))
    reference = masks(base,views,resolution)
    rows = []
    for level in levels[1:]:
        file, times = simplify(folder, source, level)
        blender = compare(file,base,reference,views,resolution,level)
        theo = compare(asset / level["file"],base,reference,views,resolution,level)
        assert theo["names_match"] and theo["triangles"] == level["triangles"]
        assert theo["per_part_target_hits"] == report["parts"]
        assert abs(level["worst_loss"] - theo["worst_loss"]) < 0.015
        rows.append({"cap":level["cap"],"theo":theo,"blender":blender,"blender_times":times})
    result = {"blender":bpy.app.version_string,"source":len(base[1]),"resolution":resolution,"levels":rows}
    (folder/"comparison.json").write_text(json.dumps(result,indent=2)+"\n",encoding="utf-8")
    print("THEO_COMPARISON",result["source"],len(rows))

if __name__=="__main__":
    main()
