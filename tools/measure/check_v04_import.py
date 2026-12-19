"""Blender background round-trip. No visual output is created by Blender.
Compare camera primary rays, depth, normals and base colours against Theo's PNGs.
"""
from array import array
from pathlib import Path
from itertools import combinations
import json
import math
import subprocess
import sys
import tempfile

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform

sys.path.insert(0, str(Path(__file__).resolve().parent))
from read_png import read

ROOT = Path(__file__).resolve().parents[2]


def linear(rgb):
    if not isinstance(rgb, str):
        return Vector(rgb)
    values = (v / 255 for v in bytes.fromhex(rgb.lstrip("#")))
    return Vector(tuple(v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in values))


def material(look, name):
    fallback = None
    for m in look["materials"]:
        if "parts" not in m:
            fallback = m
        elif any((name.startswith(key[:-1]) if key.endswith("*") else key == name) for key in m["parts"]):
            return m
    assert fallback
    return fallback


def srgb(rgb):
    return tuple(round(255 * (12.92 * v if v <= .0031308 else 1.055 * v**(1 / 2.4) - .055)) for v in rgb)


def decoded(image):
    # Blender exposes imported byte images in file colour space. The pixels
    # and UVs are both bottom-up in Blender. Work only with imported data.
    w, h = image.size
    assert not image.is_float and image.channels == 4
    data = array("f", [0.]) * (w * h * 4)
    image.pixels.foreach_get(data)
    table = [x / 12.92 if x <= .04045 else ((x + .055) / 1.055)**2.4 for x in (i / 255 for i in range(256))]
    assert all(v == 1 for v in data[3::4])
    return w, h, array("f", (table[round(v * 255)] for v in data))


def bilinear(image, uv):
    w, h, data = image
    x, y = uv.x * w - .5, uv.y * h - .5
    i, j = math.floor(x), math.floor(y)
    a, b = x - i, y - j
    samples = [(4 * (((j + v) % h) * w + (i + u) % w), weight)
               for u, v, weight in ((0, 0, (1-a)*(1-b)), (0, 1, (1-a)*b), (1, 0, a*(1-b)), (1, 1, a*b))]
    return srgb(sum(data[p+c] * k for p, k in samples) for c in range(3))


def check_material(look, obj, cache):
    expected = material(look, obj.name)
    mat = obj.active_material
    assert mat.name == expected["name"], (obj.name, mat.name, expected)
    nodes = mat.node_tree.nodes
    shader, = [node for node in nodes if node.type == "BSDF_PRINCIPLED"]
    assert abs(shader.inputs["Metallic"].default_value - expected.get("metal", 0)) < 1e-5
    assert abs(shader.inputs["Roughness"].default_value - expected.get("roughness", .46)) < 1e-5
    base = shader.inputs["Base Color"]
    if "texture" in expected:
        texture = expected["texture"]
        image_node, = [node for node in nodes if node.type == "TEX_IMAGE"]
        assert base.is_linked and image_node.image.colorspace_settings.name == "sRGB"
        assert image_node.interpolation == "Linear" and image_node.extension == "REPEAT"
        assert tuple(image_node.image.size) == (texture.get("size", 256),) * 2
        assert len(obj.data.uv_layers) == 1
        coords = obj.data.uv_layers.active.uv
        assert len(coords) == len(obj.data.loops)
        assert all(math.isfinite(x) for uv in coords for x in uv.vector)
        if mat.name not in cache:
            cache[mat.name] = decoded(image_node.image)
        return cache[mat.name], None
    else:
        assert (Vector(base.default_value[:3]) - linear(expected["color"])).length < 1e-5
        return None, srgb(base.default_value[:3])


def check_lights(look, scene):
    lights = sorted((o for o in scene.objects if o.type == "LIGHT"), key=lambda o: o.name)
    assert len(lights) == len(look["lights"])
    for obj, spec in zip(lights, look["lights"]):
        assert (Vector(obj.data.color) - linear(spec.get("color", "ffffff"))).length < 1e-5
        assert obj.data.energy > 0
        if "from" in spec:
            assert obj.data.type == "SUN"
            assert (obj.matrix_world.to_3x3().col[2] - Vector(spec["from"]).normalized()).length < 1e-5
        else:
            assert obj.data.type == "POINT"
            assert (obj.location - Vector(spec["at"])).length < 1e-5
    return len(lights)


def mesh(look, stats, scene):
    objs = {o.name: o for o in scene.objects if o.type == "MESH"}
    assert set(objs) == {p["id"] for p in stats["parts"]}
    vertices, triangles, normals, ids = [], [], [], []
    cache, finishes, uvs = {}, [], []
    for part, detail in enumerate(stats["parts"], 1):
        obj = objs[detail["id"]]
        texture, flat = check_material(look, obj, cache)
        finishes.append((texture, flat))
        base = len(vertices)
        data = obj.data
        coords = data.uv_layers.active.uv if texture else None
        assert data.has_custom_normals and len(data.polygons) == detail["triangles"]
        vertices.extend(obj.matrix_world @ v.co for v in data.vertices)
        rotation = obj.matrix_world.to_3x3()
        for f in data.polygons:
            assert len(f.vertices) == 3
            tri = tuple(base + i for i in f.vertices)
            ns = tuple(rotation @ data.corner_normals[k].vector for k in f.loop_indices)
            assert all(abs(n.length - 1) < 1e-4 for n in ns)
            triangles.append(tri)
            uvs.append(tuple(Vector((*coords[k].vector, 0)) for k in f.loop_indices) if texture else None)
            normals.append(ns)
            ids.append(part)
    tree = BVHTree.FromPolygons(vertices, triangles, all_triangles=True)
    return vertices, triangles, normals, ids, tree, uvs, finishes


def compare(camera, scene, frame, buffers, geometry):
    depth, norm, part_ids, colour = buffers
    assert (colour.kind, colour.bits, colour.srgb) == (6, 8, True)
    assert (depth.kind, depth.bits, norm.kind, norm.bits, part_ids.kind, part_ids.bits) == (4, 16, 6, 8, 0, 16)
    assert not (depth.srgb or norm.srgb or part_ids.srgb)
    vertices, triangles, normals, ids, tree, uvs, finishes = geometry
    origin = camera.matrix_world.translation
    rotation = camera.matrix_world.to_3x3()
    c = camera.data
    perspective = c.type == "PERSP"
    assert perspective == ("fov" in frame)
    assert (origin - Vector(frame["eye"])).length < 1e-5
    for i, key in enumerate(("right", "up", "back")):
        assert (rotation.col[i] - Vector(frame[key])).length < 1e-5
    for distance, key in ((c.clip_start, "near"), (c.clip_end, "far")):
        assert math.isclose(distance, frame[key], rel_tol=1e-5, abs_tol=1e-8)
    width, height = depth.width, depth.height
    corner = c.view_frame(scene=scene)[0]
    sx, sy = abs(corner.x), abs(corner.y)
    assert abs(sx / sy - width / height) < 1e-4
    if perspective:
        assert abs(2 * math.atan(sy / abs(corner.z)) - math.radians(frame["fov"])) < 1e-5
    else:
        assert abs(2 * sy - frame["height"]) < 1e-5
    step = (frame["far"] - frame["near"]) / 65535
    hit_count = missing = wrong_id = off_depth = off_normal = 0
    exceptions = []
    worst_depth, worst_n = 0.0, 0.0
    textured = worst_rgb = off_rgb = delta_rgb = 0
    for y in range(height):
        v = (1 - 2 * (y + .5) / height) * sy
        for x in range(width):
            u = (2 * (x + .5) / width - 1) * sx
            if perspective:
                start, direction = origin, rotation @ Vector((u, v, corner.z)).normalized()
            else:
                start, direction = origin + rotation @ Vector((u, v, 0)), -rotation.col[2]
            point, _, face, _ = tree.ray_cast(start, direction)
            d = depth.at(x, y)
            present = d[2:] == b"\xff\xff"
            n = norm.at(x, y)
            idx = int.from_bytes(part_ids.at(x, y), "big")
            rgb = colour.at(x, y)
            assert present == (n[3] == 255) == (idx != 0) == (rgb[3] == 255)
            if present != (face is not None):
                missing += 1
                continue
            if not present:
                continue
            hit_count += 1
            if ids[face] != idx:
                wrong_id += 1
                continue
            actual_z = (origin - point).dot(rotation.col[2])
            expected_z = frame["far"] - step * int.from_bytes(d[:2], "big")
            gap = abs(actual_z - expected_z) / step
            worst_depth = max(worst_depth, gap)
            off_depth += gap > 2
            a, b, d0 = (vertices[i] for i in triangles[face])
            texture, base = finishes[idx - 1]
            if texture:
                textured += 1
                uv = barycentric_transform(point, a, b, d0, *uvs[face])
                base = bilinear(texture, uv)
            diff = [abs(base[i] - rgb[i]) for i in range(3)]
            worst_rgb = max(worst_rgb, max(diff))
            off_rgb += max(diff) > 2
            delta_rgb += sum(diff)
            normal = barycentric_transform(point, a, b, d0, *normals[face]).normalized()
            gap = max(abs((normal[i] + 1) * 127.5 - n[i]) for i in range(3))
            worst_n = max(worst_n, gap)
            off_normal += gap > 1.1
            if gap > 1.1 and len(exceptions) < 8:
                # Shortest distance from the hit to any of its triangle's edges.
                edge = min((point - u0).cross(v0 - u0).length / (v0 - u0).length
                           for u0, v0 in ((a, b), (b, d0), (d0, a)))
                exceptions.append(dict(x=x, y=y, part=idx, blender_face=face,
                                       edge_distance_m=edge, theo=list(n[:3]),
                                       blender=[round((f + 1) * 127.5) for f in normal]))
    assert hit_count > 0
    # Differences are counted, including glancing angles and subpixel edges.
    report = dict(pixels=width * height, common_hits=hit_count, silhouette_mismatch=missing,
                  part_mismatch=wrong_id, depth_over_two_steps=off_depth,
                  worst_depth_steps=round(worst_depth, 4), normal_over_1_1=off_normal,
                  worst_normal_steps=round(worst_n, 4), normal_exceptions=exceptions,
                  textured_hits=textured, worst_rgb=worst_rgb, rgb_over_two=off_rgb,
                  mean_abs_rgb=round(delta_rgb / (3 * (hit_count - wrong_id)), 6))
    print("RAYS", report, flush=True)
    assert missing <= 2 and wrong_id <= 2
    assert off_depth <= max(2, hit_count // 500) and off_normal <= max(2, hit_count // 500)
    assert report["mean_abs_rgb"] <= .1 and off_rgb <= max(2, hit_count // 500)
    assert not any(texture for texture, _ in finishes) or textured > 100
    return report


def check_clock(scene):
    """Static attachment test in metres. Not a mechanical clearance claim."""
    trees = {}
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        verts = [obj.matrix_world @ v.co for v in obj.data.vertices]
        faces = [tuple(f.vertices) for f in obj.data.polygons]
        trees[obj.name] = BVHTree.FromPolygons(verts, faces, all_triangles=True, epsilon=1e-6)
    graph = {key: set() for key in trees}
    for a, b in combinations(trees, 2):
        if trees[a].overlap(trees[b]):
            graph[a].add(b)
            graph[b].add(a)
    seen, todo = set(), ["Boden"]
    while todo:
        key = todo.pop()
        if key in seen:
            continue
        seen.add(key)
        todo.extend(graph[key] - seen)
    assert len(seen) == len(trees) == 239, sorted(set(trees) - seen)
    assert graph["BogenGross"].isdisjoint({"ArmO", "ArmW", "ArmS"})
    assert "Hals" in graph["SockelRing2"]
    return dict(connected_to_base=len(seen), touching_pairs=sum(map(len, graph.values())) // 2,
                epsilon_m=1e-6, arm_outer_ring_intersections=0)


def check(exe, directory, name, args, look, size, fmt):
    def run(*extra):
        cmd = [exe, *args, "--look", style, "--size", "%dx%d" % size, *extra]
        p = subprocess.run(cmd, capture_output=True, check=False)
        if p.returncode:
            raise RuntimeError(cmd, p.stdout, p.stderr)
        return json.loads(p.stdout)

    print("SCENE", name, flush=True)
    style = directory / "look.json"
    style.write_text(json.dumps(look), encoding="utf-8")
    model = directory / ("scene." + fmt)
    stats = run("-o", model, "-s")
    buffers = []
    for channel in ("depth", "normal", "id", "albedo"):
        image = directory / f"{channel}.png"
        details = run("-o", image, "--pass", channel, "--samples", "1", "-m", "image")
        buffers.append(read(image))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    bpy.ops.import_scene.gltf(filepath=str(model), merge_vertices=False)
    bpy.context.view_layer.update()
    camera, = [o for o in scene.objects if o.type == "CAMERA"]
    geometry = mesh(look, stats, scene)
    result = compare(camera, scene, details["camera"], buffers, geometry)
    for spot in result["normal_exceptions"]:
        spot["name"] = stats["parts"][spot["part"] - 1]["id"]
    if name == "himmelsuhr":
        result["static_contacts"] = check_clock(scene)
    return dict(name=name, format=fmt, camera=camera.data.type, parts=len(stats["parts"]),
                triangles=len(geometry[1]), positions=sum(p["vertices"] for p in stats["parts"]),
                attribute_vertices=len(geometry[0]), materials=len(bpy.data.materials),
                textures=len(bpy.data.images), lights=check_lights(look, scene), **result)


def main():
    if not bpy.app.background:
        raise RuntimeError("Start a separate Blender background process")
    exe, output = (Path(s).resolve() for s in sys.argv[sys.argv.index("--") + 1:])
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        basic = dict(camera={"eye": [0, 0, 5], "height": 4}, lights=[{"at": [2, -1, 4], "power": 8}],
                     materials=[dict(name="Lack", color="187c76", metal=.3, roughness=.27)])
        rows = [check(exe, directory, "cube", ["b2"], basic, (128, 128), "gltf")]
        for name in ("getriebe", "handwagen", "himmelsuhr"):
            look = json.loads((ROOT / "examples/looks" / f"{name}.json").read_text(encoding="utf-8"))
            rows.append(check(exe, directory, name, ["-f", ROOT / "examples" / f"{name}.theo"],
                              look, (192, 180) if name == "himmelsuhr" else (192, 128), "glb"))
    data = dict(blender=bpy.app.version_string, models=len(rows), results=rows)
    output.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
