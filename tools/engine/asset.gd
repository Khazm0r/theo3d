extends SceneTree

var failed := 0

func check(condition: bool, why: String) -> void:
    if not condition:
        printerr("CHECK ", why)
        failed += 1

func _initialize() -> void:
    run.call_deferred()

func _triangles(n: MeshInstance3D) -> int:
    var triangles := 0
    var m := n.mesh
    check(m != null, "mesh missing")
    if not m:
        return 0
    for s in range(m.get_surface_count()):
        var arrays := m.surface_get_arrays(s)
        var indices = arrays[Mesh.ARRAY_INDEX]
        var count: int = indices.size() if indices != null else arrays[Mesh.ARRAY_VERTEX].size()
        check(count % 3 == 0, "indices")
        check(m.surface_get_material(s) != null, "material")
        triangles += int(count / 3.0)
    return triangles

func run() -> void:
    var path := "res://models/asset/"
    var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path + "asset.json"))
    var packed := load(path + "asset.tscn") as PackedScene
    if not packed:
        printerr("could not load scene")
        quit(1)
        return
    var model := packed.instantiate() as Node3D
    root.add_child(model)
    if not model.has_method("select_distance"):
        printerr("missing distance selection")
        quit(1)
        return
    var levels: Array = data.levels
    var observed := []
    for i in range(levels.size()):
        var r: Dictionary = levels[i]
        var parent := model.get_node("LOD%d" % i)
        var nodes := parent.find_children("*", "MeshInstance3D", true, false)
        if parent is MeshInstance3D:
            nodes.append(parent)
        var t := 0
        for n in nodes:
            t += _triangles(n)
        observed.append(t)
        check(t == int(r.triangles), "triangle count %d vs %d" % [t, r.triangles])
        check(nodes.size() == int(data.parts), "node count")
        var threshold := float(r.distance)
        if i > 0:
            check(model.select_distance(threshold * 0.99999) == i - 1, "just below switch")
        check(model.select_distance(threshold) == i, "at switch")
        for j in range(levels.size()):
            check(model.get_node("LOD%d" % j).visible == (i == j), "only one LOD visible")
    var shapes := model.find_children("*", "CollisionShape3D", true, false)
    var boxes: Array = [] if data.collision == null else data.collision.boxes
    check(shapes.size() == boxes.size(), "shape count")
    for i in range(mini(shapes.size(), boxes.size())):
        var shape := shapes[i] as CollisionShape3D
        var b: Dictionary = boxes[i]
        check(shape.get_parent() is StaticBody3D, "static body")
        check(shape.shape is BoxShape3D, "box")
        check(shape.position.is_equal_approx(Vector3(b.center[0], b.center[2], -b.center[1])), "center")
        check(shape.shape.size.is_equal_approx(Vector3(b.size[0], b.size[2], b.size[1])), "size")
    var cam := Camera3D.new()
    root.add_child(cam)
    cam.current = true
    model.position = Vector3(3.0, -2.0, 5.0)
    for i in range(levels.size() - 1, -1, -1):
        var lo := float(levels[i].distance)
        var hi := float(levels[i + 1].distance) if i + 1 < levels.size() else lo + 10.0
        cam.position = model.to_global(model.center) + Vector3(0, 0, (lo + hi) * 0.5)
        await process_frame
        await process_frame
        check(model.active == i, "automatic camera distance")
    print("THEO_IMPORT ", JSON.stringify({"triangles":observed, "parts":data.parts, "boxes":shapes.size(), "failed":failed}))
    quit(0 if failed == 0 else 1)
