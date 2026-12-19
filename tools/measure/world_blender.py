"""Check a world snapshot on disk. Optional Cycles image, no extra geometry."""
import argparse
import json
import math
from pathlib import Path
import struct
import sys
import time

import bpy
from mathutils import Vector

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--view", action="store_true")
    parser.add_argument("--render", type=Path)
    parser.add_argument("--width", type=int, default=1280)
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--eye", type=float, nargs=3)
    parser.add_argument("--at", type=float, nargs=3, default=(0, 0, 1.65))
    parser.add_argument("--lens", type=float, default=44)
    parser.add_argument("--ortho", type=float)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    data = json.loads((args.folder / "world.json").read_text(encoding="utf-8"))
    item = data["view" if args.view else "full"]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    t = time.perf_counter()
    bpy.ops.import_scene.gltf(filepath=str((args.folder / item["file"]).resolve()))
    elapsed = time.perf_counter() - t
    scene = bpy.context.scene
    objects = [ob for ob in scene.objects if ob.type == "MESH"]
    assert len(objects) == item["instances"], (len(objects), item["instances"])
    assert sum(len(o.data.polygons) for o in objects) == item["triangles"]
    meshes = {o.data for o in objects}
    assert len(meshes) == item["resources"]["meshes"]
    assert sum(len(m.polygons) for m in meshes) == item["resources"]["stored_triangles"]
    transforms = (args.folder / "placements.bin").read_bytes()
    max_position = max_scale = max_axis = 0.
    for obj in objects:
        i = int(obj.name.rsplit("_", 1)[-1])
        x, y, z, degrees, size = struct.unpack_from("<5f", transforms, i * 20)
        pos, rot, scale = obj.matrix_world.decompose()
        max_position = max(max_position, (pos - Vector((x, y, z))).length)
        angle = math.radians(degrees)
        axis = rot @ Vector((1, 0, 0))
        max_axis = max(max_axis, (axis - Vector((math.cos(angle), math.sin(angle), 0))).length)
        max_scale = max(max_scale, *(abs(s-size) for s in scale))
        assert all(s.material is not None for s in obj.material_slots)
    assert max(max_scale, max_position, max_axis) < .00002
    report = dict(blender=bpy.app.version_string, instances=len(objects), meshes=len(meshes),
                  triangles=item["triangles"], max_position_error=max_position,
                  max_scale_error=max_scale, max_axis_error=max_axis, import_ms=elapsed*1000)
    print("THEO_WORLD_BLENDER", json.dumps(report))
    if args.report:
        args.report.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
    if not args.render:
        return
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = args.samples
    scene.cycles.max_bounces = 4
    scene.cycles.use_denoising = True
    scene.render.resolution_percentage = 100
    scene.render.resolution_x = args.width
    scene.render.resolution_y = args.width * 9 // 16
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = str(args.render.resolve())
    scene.render.film_transparent = False
    scene.world = bpy.data.worlds.new("Sky")
    scene.world.color = (.39, .57, .81)
    sun = bpy.data.lights.new("Morning", "SUN")
    sun.energy = 4.5
    sun.angle = .095
    sun.color = (1., .812, .614)
    light = bpy.data.objects.new("Morning", sun)
    scene.collection.objects.link(light)
    light.rotation_euler = Vector((-5.1, -3.2, 6.1)).to_track_quat("Z", "Y").to_euler()
    sensor = bpy.data.cameras.new("Check")
    camera = bpy.data.objects.new("Check", sensor)
    scene.collection.objects.link(camera)
    camera.location = args.eye or data["camera"]
    camera.rotation_euler = (Vector(args.at) - camera.location).to_track_quat("-Z", "Y").to_euler()
    sensor.lens = args.lens
    if args.ortho:
        sensor.type = "ORTHO"
        sensor.ortho_scale = args.ortho
    scene.camera = camera
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = .35
    bpy.ops.render.render(write_still=True)

if __name__ == "__main__":
    main()
