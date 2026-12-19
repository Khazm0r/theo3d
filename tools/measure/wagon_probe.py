"""Independent Blender readback of Theo's handcart. No model construction here."""
from pathlib import Path
import sys
import bpy
from mathutils import Vector

source, output = (Path(s).resolve() for s in sys.argv[sys.argv.index("--") + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(source))
s = bpy.context.scene
parts = list(s.objects)
assert len(parts) == 106
assert sum(len(obj.data.polygons) for obj in parts) == 7524
points = [obj.matrix_world @ v.co for obj in parts for v in obj.data.vertices]
for reduce, expected in [(min, (-1.762, -.62, 0.)), (max, (.92, .62, .87))]:
    assert all(abs(reduce(p[i] for p in points) - x) < 1e-6 for i, x in enumerate(expected))

# Diagnostic studio only. The GLB contains positions and indices, no materials.
def matte(name, rgb):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    bsdf = material.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*rgb, 1)
    bsdf.inputs["Roughness"].default_value = .64
    return material

clay = matte("clay", (.105, .256, .35))
for part in parts:
    part.data.materials.clear()
    part.data.materials.append(clay)
bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, -.0001))
bpy.context.object.data.materials.append(matte("floor", (.70, .69, .66)))

def aim(obj, point):
    obj.rotation_euler = (Vector(point) - obj.location).to_track_quat("-Z", "Y").to_euler()

for pos, size, power, color in [
        ((-2, -3, 5), 3.2, 410, (1, .95, .88)),
        ((1, 2.5, 3.8), 3, 310, (.85, .95, 1)),
        ((3, -1, 2.8), 2, 90, (.9, .92, 1))]:
    bpy.ops.object.light_add(type="AREA", location=pos)
    lamp = bpy.context.object
    lamp.data.energy = power
    lamp.data.size = size
    lamp.data.color = color
    aim(lamp, (0, 0, .35))

s.world = bpy.data.worlds.new("studio")
s.world.color = (.5, .5, .5)
bpy.ops.object.camera_add(location=(-3.1, -4.6, 2.75))
s.camera = bpy.context.object
s.camera.data.type = "ORTHO"
s.camera.data.ortho_scale = 3.3
aim(s.camera, (-.25, 0, .49))
s.render.engine = "CYCLES"
s.cycles.device = "CPU"
s.cycles.samples = 256
s.cycles.use_adaptive_sampling = True
s.cycles.adaptive_threshold = .012
s.cycles.seed = 7
s.cycles.use_denoising = False
s.cycles.max_bounces = 4
s.render.resolution_x = 1280
s.render.resolution_y = 840
s.render.resolution_percentage = 100
s.render.image_settings.file_format = "PNG"
s.render.image_settings.color_mode = "RGB"
s.render.filepath = str(output)
s.view_settings.view_transform = "AgX"
s.view_settings.look = "AgX - Medium High Contrast"
bpy.ops.render.render(write_still=True)
