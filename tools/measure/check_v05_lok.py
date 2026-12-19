"""Check both versions of the locomotive in a separate factory-startup Blender process."""
import json
import sys
from pathlib import Path

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_v04_import import check_material

LOOK = json.loads((Path(__file__).resolve().parents[2] / 'examples/agent/lok.look.json').read_text(encoding='utf-8'))


def check(directory, name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    glb = directory / (name + ".glb")
    parts = json.loads(glb.with_suffix(".json").read_text(encoding="utf-8"))["parts"]
    source = {p["id"]: p for p in parts}
    assert bpy.ops.import_scene.gltf(filepath=str(glb)) == {"FINISHED"}
    bpy.context.view_layer.update()
    objects = {o.name: o for o in bpy.context.scene.objects if o.type == "MESH"}
    assert len(objects) == len(source) == 239 and objects.keys() == source.keys()
    styled = name != "roh"
    bounds = {}
    worst = triangles = 0
    materials = set()
    textures = {}
    textured = 0
    for label, obj in objects.items():
        ref = source[label]
        mesh = obj.data
        mesh.calc_loop_triangles()
        count = len(mesh.loop_triangles)
        triangles += count
        assert count == ref["triangles"], label
        texture = check_material(LOOK, obj, textures)[0] if styled else None
        assert len(mesh.uv_layers) == int(texture is not None)
        textured += int(texture is not None)
        assert len(mesh.materials) == int(styled)
        if styled:
            materials.add(mesh.materials[0].name)
        pts = [obj.matrix_world @ v.co for v in mesh.vertices]
        box = [[fn(p[a] for p in pts) for a in range(3)] for fn in (min, max)]
        bounds[label] = box
        worst = max(worst, *(abs(box[r][a] - ref["bounds"][r][a]) for a in range(3) for r in range(2)))
    assert triangles == 27464 and worst < 0.0000001, (triangles, worst)
    assert len(materials) == (7 if styled else 0)
    assert textured == (14 if styled else 0)

    def center(label, axis):
        return sum(row[axis] for row in bounds[label]) * 0.5

    gaps = [bounds[f"Reifen{side}{i}"][0][2] - bounds["Schiene" + side][1][2]
            for side in "LR" for i in (1, 2, 3)]
    before = name == "vorher"
    axle = center("Achse3", 0) - center("Achse2", 0)
    boiler = bounds["Kessel"][1][0]
    vent = center("Luefter", 2)
    assert all(abs(g - (0.009 if before else 0)) < 1e-7 for g in gaps)
    assert abs(axle - (0.092 if before else 0.061)) < 1e-7
    assert abs(boiler - (0.038 if before else 0.095)) < 1e-7
    assert abs(vent - (0.181 if before else 0.155)) < 1e-7
    return dict(id=name, parts=len(objects), triangles=triangles, materials=len(materials),
                textured=textured, worst_bound_m=worst, rail_gaps_m=gaps, axle_m=axle, boiler_end_m=boiler, vent_z_m=vent)


if __name__ == "__main__":
    folder, out = map(Path, sys.argv[sys.argv.index("--") + 1:])
    report = dict(blender=bpy.app.version_string, cases=[check(folder, n) for n in ("vorher", "roh", "lok")])
    out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
