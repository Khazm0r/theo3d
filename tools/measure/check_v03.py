"""Blender background audit of exported v3 examples and gear clearances.
Run with factory settings. Reads geometry solely from generated GLB files.
"""

from itertools import combinations
import json
import math
from pathlib import Path
import sys
import tempfile

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_v02b import check_model

EXAMPLES = ("lochplatte.theo", "lochplatte.json", "halter.theo", "sechskant.theo",
            "insel.theo", "kammer-offen.theo", "flansch-v3.theo", "getriebe.theo")


def mesh_data(obj):
    points = [obj.matrix_world @ v.co for v in obj.data.vertices]
    faces = [tuple(f.vertices) for f in obj.data.polygons]
    return points, faces


def tree(mesh):
    return BVHTree.FromPolygons(*mesh, all_triangles=True)


def rotate(mesh, x, angle):
    center = Vector((x, 0, 0))
    rot = Matrix.Rotation(angle, 3, "Z")
    return [rot @ (p - center) + center for p in mesh[0]], mesh[1]


def verify_drive():
    data = {o.name: mesh_data(o) for o in bpy.context.scene.objects if o.type == "MESH"}
    if len(data) != 13:
        raise ValueError("unexpected part count")
    bvh = {key: tree(mesh) for key, mesh in data.items()}
    supports = {frozenset(("Welle" + side, "Kopf" + side)) for side in "LR"}
    for side in "LR":
        z1 = max(p.z for p in data["Welle" + side][0])
        z2 = min(p.z for p in data["Kopf" + side][0])
        if max(abs(z1 - .014), abs(z2 - .014), abs(z1 - z2)) > 1e-8:
            raise ValueError("shaft and cap must meet at 14 mm")
    disjoint = 0
    for a, b in combinations(sorted(data), 2):
        if frozenset((a, b)) in supports:
            continue
        if bvh[a].overlap(bvh[b]):
            raise ValueError(f"unexpected surface contact {a}, {b}")
        # With disconnected boundaries excluded, a point strictly inside the
        # other solid would indicate containment without a surface crossing.
        for point, other in ((data[a][0][0], b), (data[b][0][0], a)):
            near, normal, _, _ = bvh[other].find_nearest(point)
            if (point - near).dot(normal) < -1e-7:
                raise ValueError(f"possible containment {a}, {b}")
        disjoint += 1

    sample_count = 121
    smallest = math.inf
    for i in range(sample_count):
        fraction = i / (sample_count - 1)
        large = rotate(data["Rad"], -.036, fraction * math.tau / 24)
        small = rotate(data["Ritzel"], .0545, -fraction * math.tau / 16)
        a, b = tree(large), tree(small)
        if a.overlap(b):
            raise ValueError(f"gear collision at sample {i}")
        # Vertex-to-surface samples, deliberately not a bound for all angles
        # or for edge-to-edge distances. Distances are in metres.
        for verts, other, sign in ((large[0], b, 1), (small[0], a, -1)):
            for p in verts:
                if sign * (p.x - .018) > -.010 and abs(p.y) < .024:
                    smallest = min(smallest, other.find_nearest(p)[-1])
    if not math.isfinite(smallest) or smallest <= 0:
        raise ValueError("no clearance samples")
    return dict(independent_parts=len(data), static_pairs_disjoint=disjoint,
                static_cap_contacts=len(supports), gear_samples=sample_count,
                gear_surface_intersections=0, input_rotation_deg=15,
                output_rotation_deg=-22.5, smallest_sampled_vertex_distance_mm=smallest * 1000)


def main():
    if not bpy.app.background:
        raise RuntimeError("Use a new Blender background process")
    exe, output = (Path(s).resolve() for s in sys.argv[sys.argv.index("--") + 1:])
    with tempfile.TemporaryDirectory() as tmp:
        rows = [check_model(exe, model, Path(tmp)) for model in EXAMPLES]
        drive = verify_drive()
    data = dict(blender=bpy.app.version_string, models=len(rows), results=rows, drive=drive)
    output.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print("Validated v3 GLB round trips", len(rows), drive)


if __name__ == "__main__":
    main()
