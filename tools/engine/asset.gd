extends SceneTree

var failed := 0

func check(condition: bool, why: String) -> void:
    if not condition:
        printerr("CHECK ", why)
        failed += 1

func _initialize() -> void:
    run.call_deferred()

var normal_surfaces := 0

func _triangles(n: MeshInstance3D, normal_size: int) -> int:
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
        if normal_size > 0:
            var mat := n.get_active_material(s) as BaseMaterial3D
            check(arrays[Mesh.ARRAY_TEX_UV] != null and arrays[Mesh.ARRAY_TANGENT] != null, "normal map basis")
            check(mat != null and mat.normal_enabled and mat.normal_texture != null, "normal map material")
            if mat != null and mat.normal_texture != null:
                var tex := mat.normal_texture
                check(tex.get_width() == normal_size and tex.get_height() == normal_size, "normal map size")
                normal_surfaces += 1
        triangles += int(count / 3.0)
    return triangles

func check_ground(path: String, model: Node3D, shapes: Array) -> void:
    var grid: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path + "heightmap.json"))
    check(shapes.size() == 1, "one terrain shape")
    var holder := shapes[0] as CollisionShape3D
    var field := holder.shape as HeightMapShape3D
    check(field != null and field.map_width == grid.width and field.map_depth == grid.width, "height grid size")
    var side := int(grid.width)
    var spacing := float(grid.step)
    var origin := Vector3(grid.center[0], 0, -grid.center[1])
    check(holder.position.is_equal_approx(origin), "terrain origin")
    check(holder.scale.is_equal_approx(Vector3.ONE * spacing), "terrain scale")
    var values := field.map_data
    for i in range(values.size()):
        check(is_equal_approx(values[i] * spacing, grid.heights[i]) or absf(values[i] * spacing - grid.heights[i]) < 0.00001, "grid sample")
    await physics_frame
    await physics_frame
    var state := model.get_world_3d().direct_space_state
    var worst := 0.0
    var hits := 0
    for x in range(0, side - 1, maxi(1, (side - 1) / 5)):
        for y in range(0, side - 1, maxi(1, (side - 1) / 6)):
            var i := y * side + x
            var point := origin + Vector3(x + 0.21 - (side - 1) / 2.0, 0, y + 0.35 - (side - 1) / 2.0) * spacing
            var expected: float = grid.heights[i] * 0.44 + grid.heights[i + 1] * 0.21 + grid.heights[i + side] * 0.35
            var result := state.intersect_ray(PhysicsRayQueryParameters3D.create(point + Vector3.UP * 400, point - Vector3.UP * 400))
            check(not result.is_empty(), "terrain ray")
            if not result.is_empty():
                worst = maxf(worst, absf(float(result.position.y) - expected))
                hits += 1
    print("THEO_GROUND ", JSON.stringify({"hits":hits,"max_m":worst}))
    check(worst < 0.002, "height mismatch %f" % worst)

func check_opening(model: Node3D, section: Dictionary) -> void:
    await physics_frame
    await physics_frame
    var state := model.get_world_3d().direct_space_state
    var passed := 0
    for sx in [-0.46, 0.0, 0.46, 0.72]:
        for sy in [0.12, 0.51, 0.94, 1.12]:
            var point := Vector3(sx * section.width, sy * section.height, 0)
            var hit := state.intersect_ray(PhysicsRayQueryParameters3D.create(point + Vector3.BACK * 20, point + Vector3.FORWARD * 20))
            var open: bool = absf(sx) < 0.5 and sy < 1.0
            check(hit.is_empty() == open, "passage and piers")
            if hit.is_empty():
                passed += 1
    print("THEO_GATE ", JSON.stringify({"tested":16, "clear":passed}))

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
            t += _triangles(n, int(r.get("normal_map", {}).get("size", 0)))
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
    var terrain: bool = data.collision != null and data.collision.type == "heightmap"
    var boxes: Array = [] if data.collision == null or terrain else data.collision.boxes
    if terrain:
        await check_ground(path, model, shapes)
    else:
        check(shapes.size() == boxes.size(), "shape count")
    for i in range(mini(shapes.size(), boxes.size())):
        var shape := shapes[i] as CollisionShape3D
        var b: Dictionary = boxes[i]
        check(shape.get_parent() is StaticBody3D, "static body")
        check(shape.shape is BoxShape3D, "box")
        check(shape.position.is_equal_approx(Vector3(b.center[0], b.center[2], -b.center[1])), "center")
        check(shape.shape.size.is_equal_approx(Vector3(b.size[0], b.size[2], b.size[1])), "size")
    if data.has("generated") and data.generated.features.get("module") == "gate" and not boxes.is_empty():
        await check_opening(model, data.generated.features.opening)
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
    print("THEO_IMPORT ", JSON.stringify({"triangles":observed, "normal_surfaces":normal_surfaces, "parts":data.parts, "boxes":boxes.size(), "heightmap":terrain, "failed":failed}))
    quit(0 if failed == 0 else 1)
