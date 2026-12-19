"""Blender background audit of the actual 0.2b GLBs, using factory settings.

blender -b --factory-startup --disable-autoexec --python-exit-code 1 \
    --python tools/measure/check_v02b.py -- target/release/theo.exe out/roundtrip.json
"""

import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

import bmesh
import bpy


ROOT = Path(__file__).resolve().parents[2]
MODELS = ("bohrung.theo", "fase.theo", "kammer.json", "schnittmenge.theo",
          "tunnel.theo", "vereinigung.theo")


def check_model(executable, model, directory):
    path = directory / "model.glb"
    report = json.loads(subprocess.check_output(
        [executable, "-f", ROOT / "examples" / model, "-s", "-o", path]
    ))
    if not report["ok"]:
        raise RuntimeError(model)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path), merge_vertices=False)
    objects = {o.name: o for o in bpy.context.scene.objects if o.type == "MESH"}
    if set(objects) != {part["id"] for part in report["parts"]}:
        raise ValueError(f"{model} has unexpected objects: {list(objects)}")
    rows = []
    for part in report["parts"]:
        obj = objects[part["id"]]
        mesh = bmesh.new()
        try:
            mesh.from_mesh(obj.data)
            mesh.transform(obj.matrix_world)
            mesh.normal_update()
            topology = all(v.is_manifold for v in mesh.verts) and all(
                e.is_manifold and e.is_contiguous for e in mesh.edges
            )
            volume = mesh.calc_volume(signed=True)
            area = math.fsum(f.calc_area() for f in mesh.faces)
            chi = len(mesh.verts) - len(mesh.edges) + len(mesh.faces)
            expected = part["volume"] * (-1 if part.get("role") == "cavity" else 1)
            if not (topology and chi == 2 - 2 * part["genus"]
                    and len(mesh.faces) == part["triangles"]
                    and len(mesh.verts) == part["vertices"]
                    and math.isclose(volume, expected, rel_tol=1e-5)
                    and math.isclose(area, part["area"], rel_tol=1e-5)):
                raise ValueError(f"{model}, {part}, {volume=}, {area=}, {topology=}, {chi=}")
            rows.append(dict(name=obj.name, triangles=len(mesh.faces), vertices=len(mesh.verts),
                             euler=chi, manifold=topology, signed_volume=volume, area=area,
                             relative_error=abs(volume / expected - 1)))
        finally:
            mesh.free()
    if "volume" in report or len(rows) == 1:
        volume = math.fsum(r["signed_volume"] for r in rows)
        if not math.isclose(volume, report.get("volume", report["parts"][0]["volume"]), rel_tol=1e-5):
            raise ValueError(f"{model} material volume {volume}")
        return dict(model=model, material_volume=volume, shells=rows)
    # Independent parts may overlap. There is no combined material volume.
    return dict(model=model, shells=rows)


def main():
    if not bpy.app.background:
        raise RuntimeError("Run in a new background process with factory settings")
    exe, output = (Path(s).resolve() for s in sys.argv[sys.argv.index("--") + 1:])
    with tempfile.TemporaryDirectory() as tmp:
        rows = [check_model(exe, model, Path(tmp)) for model in MODELS]
    data = dict(blender=bpy.app.version_string, models=len(rows), results=rows)
    output.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print("Validated GLB round trips", len(rows))


if __name__ == "__main__":
    main()
