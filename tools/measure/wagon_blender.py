"""Blender side of check_v05_wagon. Run only the two local, published fixtures."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter_ns as ns

import bpy

root = Path(__file__).resolve().parent
out = Path(sys.argv[sys.argv.index("--")+1])
fixture = (root / "wagon.json").read_bytes()
direct = (root / "wagon_data.py").read_text(encoding="utf-8")
if sha256(fixture.replace(b"\r\n", b"\n")).hexdigest() != "5ba152ee7621171811c612761ee96d564e40b2f11bbaf58e6ad309211d3ecf4e":
    raise ValueError("unexpected handcart reference")
if sha256(direct.encode()).hexdigest() != "7c82e5247b84908214d5f63e6d2df1bf1c5061be7c77a34fb2de746302d6d2be":
    raise ValueError("unexpected Blender data reference")
operators = json.loads(fixture)[0]["blender"]


def emit(marker, data):
    print("\n" + marker + json.dumps(data, ensure_ascii=True, separators=(",",":")), flush=True)


while True:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    assert not bpy.context.scene.objects[:]
    emit("RACE_READY ", bpy.app.version_string)
    buf = sys.stdin.buffer.readline()
    if not buf or buf.strip() == b"end":
        break
    mode, received = json.loads(buf.decode("utf-8"))
    program = direct if mode.startswith("data") else operators
    if received != program:
        raise ValueError("input differs from fixed local job")
    start = ns()
    exec(compile(program, "wagon", "exec"), {"bpy":bpy})
    bpy.context.view_layer.update()
    body = ns()-start
    if mode.endswith("-glb"):
        status = bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", export_yup=True, export_materials="NONE",
                                           export_apply=True, export_normals=False,export_texcoords=False,
                                           export_cameras=False,export_lights=False)
        assert status == {"FINISHED"}
    end = ns()
    emit("RACE_DONE ",[start,body,end-start])
    assert len(bpy.context.scene.objects) == 106
