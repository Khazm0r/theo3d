extends SceneTree

var failed := 0
var triangles := {}
var checked := 0

func check(condition: bool, why: String) -> void:
    if not condition:
        if failed < 10:
            printerr("CHECK ", why)
        failed += 1

func _initialize() -> void:
    run.call_deferred()

func count(m: Mesh) -> int:
    if triangles.has(m):
        return triangles[m]
    var t := 0
    for s in m.get_surface_count():
        var arrays := m.surface_get_arrays(s)
        var indices = arrays[Mesh.ARRAY_INDEX]
        var n: int = indices.size() if indices != null else arrays[Mesh.ARRAY_VERTEX].size()
        check(n % 3 == 0, "indices")
        check(m.surface_get_material(s) != null, "material")
        t += int(n / 3.0)
    triangles[m] = t
    return t

func inspect(model: Node3D, data: Dictionary, initial: bool) -> Array:
    var n := 0
    var t := 0
    var draws := 0
    for i in data.batches.size():
        var b: Dictionary = data.batches[i]
        var item: MultiMeshInstance3D = model.draws[i]
        var m := item.multimesh
        var level: int = model.active[i]
        if initial:
            var expected := -1 if b.level == null else int(b.level)
            check(level == expected, "initial LOD")
        check(item.visible == (level >= 0), "visibility")
        check(m.instance_count == int(b.count), "batch size")
        if level >= 0:
            var target: Dictionary = data.prototypes[int(b.prototype)].levels[level]
            var faces := count(m.mesh)
            check(faces == int(target.triangles), "LOD triangles")
            check(m.mesh.get_surface_count() == target.surfaces.size(), "surfaces")
            n += m.instance_count
            t += m.instance_count * faces
            draws += 1
    return [n,t,draws]

func run() -> void:
    var path := "res://models/hamlet/"
    var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path + "world.json"))
    var packed := load(path + "world.tscn") as PackedScene
    if not packed:
        printerr("could not load scene")
        quit(1)
        return
    var model := packed.instantiate() as Node3D
    root.add_child(model)
    if not model.has_method("select_local") or model.draws.size() != data.batches.size():
        printerr("missing batches")
        quit(1)
        return
    model.automatic = false
    var positions := FileAccess.get_file_as_bytes(path+"placements.bin")
    check(positions.size() == data.full.instances * 20, "transform count")
    for i in int(data.full.instances):
        var a := i * 20
        var r := i * 5
        var p := Vector3(positions.decode_float(a), positions.decode_float(a+8), -positions.decode_float(a+4))
        var local := Vector3(model.placements[r], model.placements[r+1], model.placements[r+2])
        check(local.is_equal_approx(p), "position")
        check(is_equal_approx(model.placements[r+3], positions.decode_float(a+12)), "yaw")
        check(is_equal_approx(model.placements[r+4], positions.decode_float(a+16)), "scale")
    var stored := 0
    for i in data.prototypes.size():
        for j in data.prototypes[i].levels.size():
            var level: Dictionary = data.prototypes[i].levels[j]
            var m: Mesh = model._models[i][j]
            check(count(m) == level.triangles, "library triangles")
            stored += count(m)
    check(stored == data.library.stored_triangles, "stored triangles")
    var initial := inspect(model, data, true)
    check(initial == [int(data.view.instances), int(data.view.triangles), int(data.view.batches)], "initial stats")
    var shapes := model.find_children("*", "CollisionShape3D", true, false)
    check(shapes.size() == data.stats.colliders, "collision count")
    for shape in shapes:
        check(shape.shape is BoxShape3D or shape.shape is HeightMapShape3D, "valid collision")
    var tested := {}
    for i in data.batches.size():
        var b: Dictionary = data.batches[i]
        var m := int(b.prototype)
        if tested.has(m):
            continue
        tested[m] = true
        var center := Vector3(b.center[0], b.center[2], -b.center[1])
        var levels: Array = data.prototypes[m].levels
        for j in levels.size():
            var d := float(levels[j].distance)
            if d >= model.cutoff:
                continue
            var stop: float = minf(model.cutoff, levels[j+1].distance) if j+1 < levels.size() else model.cutoff
            model.select_local(center + Vector3.RIGHT * (float(b.radius)+(d+stop)*0.5))
            check(int(model.active[i]) == j, "select LOD")
            check(model.draws[i].multimesh.mesh == model._models[m][j], "shared mesh")
            checked += 1
    model.select_local(Vector3(10000000, 10000000, 10000000))
    check(inspect(model, data, false) == [0,0,0], "cutoff")
    model.position = Vector3(5, 1, -3)
    model.rotation.y = 0.3
    var camera := Camera3D.new()
    root.add_child(camera)
    camera.global_position = model.to_global(model.eye)
    camera.current = true
    model.automatic = true
    await process_frame
    await process_frame
    check(inspect(model, data, true) == initial, "camera replay")
    print("THEO_WORLD ", JSON.stringify({"failed":failed, "levels":checked, "initial":initial,
        "instances":int(data.full.instances), "stored":stored, "meshes":triangles.size(),
        "colliders":shapes.size(), "godot":Engine.get_version_info().string}))
    camera.queue_free()
    model.queue_free()
    await process_frame
    quit(1 if failed else 0)
