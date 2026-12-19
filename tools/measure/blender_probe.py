"""Blender-only adapter for the fixed, locally authored benchmark programs."""
import bpy
import json
import sys

source, output = sys.argv[sys.argv.index("--") + 1:]
with open(source, encoding="utf-8") as file:
    cases = json.load(file)

results = {}
for case in cases:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if "glb" in case:
        bpy.ops.import_scene.gltf(filepath=case["glb"])
    else:
        env = {"bpy": bpy}
        exec(compile(case["blender"], case["id"], "exec"), env)
        try:
            compile(case["blender"] + "?", case["id"], "exec")
        except SyntaxError:
            pass
        else:
            raise ValueError("the intentionally broken program must be rejected")
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    parts = []
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            raise ValueError(f"{case['id']}: unexpected non-mesh object")
        evaluated = obj.evaluated_get(deps)
        mesh = evaluated.to_mesh()
        mesh.calc_loop_triangles()
        parts.append({
            "vertices": [list(evaluated.matrix_world @ v.co) for v in mesh.vertices],
            "triangles": [list(f.vertices) for f in mesh.loop_triangles],
        })
        evaluated.to_mesh_clear()
    results[case["id"]] = parts

with open(output, "w", encoding="utf-8") as file:
    json.dump({"version": bpy.app.version_string, "scenes": results}, file, allow_nan=False)
