"""Light a real, unmodified GLB readback for the documentation.

Requires a separate Blender background process. Only this readback has
materials, a floor, camera and studio lighting. The assembly is not rebuilt.
"""
import argparse
from pathlib import Path
import sys

import bpy
from mathutils import Vector


def material(name, color, metal, roughness):
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None:
        mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = roughness
    return mat


def aim(obj, point):
    obj.rotation_euler = (Vector(point) - obj.location).to_track_quat("-Z", "Y").to_euler()


def main():
    if not bpy.app.background:
        raise RuntimeError("Run in a new Blender background process")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path)
    parser.add_argument("png", type=Path)
    parser.add_argument("--preview", action="store_true")
    parser.add_argument("--optix", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(args.glb.resolve(strict=True)))
    scene = bpy.context.scene
    parts = {obj.name: obj for obj in scene.objects if obj.type == "MESH"}
    if len(parts) != 13 or sum(len(o.data.polygons) for o in parts.values()) != 8532:
        raise ValueError("unexpected assembly")
    points = [obj.matrix_world @ p.co for obj in parts.values() for p in obj.data.vertices]
    copper = material("Copper", (.82, .31, .12), .82, .295)
    silver = material("Nickel", (.70, .76, .80), .85, .27)
    plate = material("Blue anodised", (.028, .095, .155), .58, .36)
    steel = material("Steel", (.19, .23, .28), .89, .26)
    bronze = material("Bronze", (.72, .44, .145), .76, .30)
    for name, obj in parts.items():
        shader = {"Rad": copper, "Ritzel": silver, "Platte": plate}.get(name)
        if shader is None:
            shader = bronze if name.startswith("Bund") else (
                silver if name.startswith("Bolzen") else steel)
        obj.data.materials.clear()
        obj.data.materials.append(shader)

    bpy.ops.mesh.primitive_plane_add(size=10, location=(0, 0, min(p.z for p in points) - 1e-6))
    bpy.context.object.data.materials.append(material("Table", (.28, .32, .36), 0, .74))
    scene.world = bpy.data.worlds.new("Studio")
    scene.world.color = (.42, .46, .52)
    for position, width, height, power, color in [
        ((-.22, -.19, .36), .32, .23, 3.75, (1, .94, .84)),
        ((.19, .29, .20), .14, .37, 1.75, (.82, .91, 1)),
        ((.18, -.03, .065), .045, .28, .67, (.84, .93, 1)),
        ((-.19, .09, .12), .14, .26, 1.12, (1, .86, .68)),
    ]:
        bpy.ops.object.light_add(type="AREA", location=position)
        light = bpy.context.object
        light.data.energy = power
        light.data.shape = "RECTANGLE"
        light.data.size, light.data.size_y, light.data.color = width, height, color
        aim(light, (0, 0, 0))

    bpy.ops.object.camera_add(location=(-.13, -.39, .468))
    cam = scene.camera = bpy.context.object
    cam.data.type = "ORTHO"
    cam.data.clip_start = .001
    aim(cam, (0, 0, 0))
    bpy.context.view_layer.update()
    inv = cam.matrix_world.inverted()
    projected = [inv @ p for p in points]
    u, v = [(min(p[i] for p in projected), max(p[i] for p in projected)) for i in [0, 1]]
    cam.location += cam.matrix_world.to_quaternion() @ Vector((sum(u) / 2, sum(v) / 2, 0))
    width, height = 1600, 1120
    cam.data.ortho_scale = max(u[1] - u[0], (v[1] - v[0]) * width / height) * 1.135

    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    if args.optix:
        pref = bpy.context.preferences.addons["cycles"].preferences
        pref.compute_device_type = "OPTIX"
        pref.refresh_devices()
        for device in pref.devices:
            device.use = device.type == "OPTIX"
        if not any(d.use for d in pref.devices):
            raise RuntimeError("No OptiX device")
        scene.cycles.device = "GPU"
    scene.cycles.samples = 32 if args.preview else 768
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = .012 if args.preview else .003
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.cycles.seed = 24
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 50 if args.preview else 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.filepath = str(args.png.resolve())
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = -.85
    scene.view_settings.look = "AgX - Medium High Contrast"
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
