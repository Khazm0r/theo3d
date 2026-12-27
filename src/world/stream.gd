extends Node3D
## Loads the tiles of a large area around the camera and lets go of those far
## behind, without a pause. Switch off `automatic` to lead it with `eye`.
## Reading and building happens in the background. Each frame adds a few
## finished parts.

## A tile is a list of its scene, the X and Z of its corner, its side, or its
## two sides as a vector, and the metres from the camera at which it is loaded.
## A sixth entry moves it. A tile can be a whole area with tiles of its own.
@export var tiles: Array = []
@export var automatic := true
## Place of the camera, in the coordinates of this node.
@export var eye := Vector3.ZERO
## Loaded tiles stay this much longer, so that turning back costs nothing.
@export var margin := 200.0
## Metres that the camera can go while a tile is read. So much nearer it takes
## the place of its simple forms, which look the same up to there.
@export var ahead := 200.0
## Milliseconds that a frame spends on new and old tiles, for all nodes with
## this script together.
@export var budget := 1.5
## Simple forms of all that is seen from far away. They stand in for every tile
## that is not loaded and share one shader.
@export var distant: PackedScene
@export var paint: Shader
## By the number of the tile: mesh, first of the `places`, their number, size of
## the thing and radius around all of them.
@export var groups: Dictionary
@export var places: PackedFloat32Array
## Pretended rooms of the buildings in a tile, one list for each choice of
## colours.
@export var pretended: Dictionary
signal loaded(tile: int)
# Models of all tiles, in memory for as long as one of them is loaded.
var _library: PackedScene
var _models: Array[Mesh] = []
static var _frame := -1
static var _left := 0
var _worlds := {}
var _parts := {}
var _old: Array[Node] = []
var _job := -1
var _task := -1
var _made: Node3D
# Opens once per frame for the work in the background.
var _gate := Semaphore.new()
var _settings := {}
var _simple := {}
var _made_simple := false

func _ready() -> void:
    if not _made_simple:
        prepare()

## Build the simple forms. This needs no scene tree, a thread can do it. The
## gate opens once per frame and keeps its portions small.
func prepare(gate: Semaphore = null) -> void:
    _made_simple = true
    # Tiles look like the scene they belong to.
    for key in ["cutoff", "full_detail", "surfaces", "small", "water", "hide_rooms", "windows"]:
        var value: Variant = get_parent().get(key)
        if value != null:
            _settings[key] = value
    if distant == null:
        return
    if _settings.get("full_detail", false) or float(_settings.get("small", 300.0)) <= 0.0:
        # Nothing may be simple, so everything has to be there.
        for i in groups:
            tiles[i][4] = _settings.get("cutoff", 1000.0)
        return
    var meshes := {}
    var resources := distant.instantiate()
    var material := ShaderMaterial.new()
    material.resource_name = "ThFar"
    material.shader = paint
    for item in resources.find_children("*", "MeshInstance3D", true, false):
        var mesh: Mesh = item.mesh
        meshes[str(item.name)] = mesh
        for k in mesh.get_surface_count():
            var old := mesh.surface_get_material(k)
            # The tiles show the same meshes and find it there.
            if old is BaseMaterial3D and old.resource_name == "ThFar":
                mesh.surface_set_material(k, material)
    resources.free()
    var count := 0
    for i in groups:
        var group := Node3D.new()
        group.name = "Far%d" % i
        group.position = _place(i)
        for row in groups[i]:
            if meshes.has(row[0]):
                group.add_child(_stand_in(row, meshes[row[0]]))
                count += 1
                if gate and count % 16 == 0:
                    while gate.try_wait():
                        pass
                    gate.wait()
        if _settings.get("windows", false):
            for list in pretended.get(i, []):
                var node: MultiMeshInstance3D = get_parent().pretend(list)
                for kind: GeometryInstance3D in [node] + node.get_children():
                    kind.visibility_range_end = _settings.get("cutoff", 1000.0) \
                        + 0.5 * kind.get_aabb().size.length()
                group.add_child(node)
        add_child(group)
        _simple[i] = group

func _stand_in(row: Array, mesh: Mesh) -> MultiMeshInstance3D:
    var instances := MultiMesh.new()
    instances.transform_format = MultiMesh.TRANSFORM_3D
    instances.mesh = mesh
    instances.instance_count = int(row[2])
    var data := PackedFloat32Array()
    for i in instances.instance_count:
        var k := 5 * (int(row[1]) + i)
        var turn := deg_to_rad(places[k + 3])
        var c := cos(turn) * places[k + 4]
        var s := sin(turn) * places[k + 4]
        data.append_array([c, 0.0, s, places[k], 0.0, places[k + 4], 0.0, places[k + 1],
            -s, 0.0, c, places[k + 2]])
    instances.buffer = data
    var draw := MultiMeshInstance3D.new()
    draw.multimesh = instances
    # Farther away than any shadow is drawn.
    draw.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
    var small: float = _settings.get("small", 300.0)
    var cutoff: float = _settings.get("cutoff", 1000.0)
    draw.visibility_range_end = minf(small * float(row[3]), cutoff) + float(row[4])
    return draw

# Either a tile or its simple forms, changed in one frame.
func _show(i: int, near: bool) -> void:
    var world: Node3D = _worlds[i]
    if near and _simple.has(i) and world.has_method("select_local"):
        # It has slept so far.
        world.select_local(eye - _place(i))
    world.visible = near
    if _simple.has(i):
        _simple[i].visible = not near

func _near(i: int) -> bool:
    if not _simple.has(i):
        return true
    # A little longer than needed, or a step back and forth would change it.
    var more := 15.0 if _worlds[i].visible else 0.0
    return _away(i) < float(tiles[i][4]) - ahead + more

## True when every tile in reach is complete.
func settled() -> bool:
    return complete(INF)

## The same for the tiles within these metres of `eye`.
func complete(metres: float) -> bool:
    for i in tiles.size():
        if _away(i) > minf(metres, tiles[i][4]):
            continue
        if not _worlds.has(i) or _parts.has(i):
            return false
        var inner: Node = _worlds[i].get_node_or_null("Tiles")
        if inner and not inner.complete(metres):
            return false
    return true

func _away(i: int) -> float:
    var tile: Array = tiles[i]
    var low := Vector2(tile[1], tile[2])
    var here := Vector2(eye.x, eye.z)
    var side: Vector2 = tile[3] if tile[3] is Vector2 else Vector2.ONE * float(tile[3])
    return here.distance_to(here.clamp(low, low + side))

func _next() -> int:
    var best := -1
    var nearest := INF
    for i in tiles.size():
        var away := _away(i)
        if away < nearest and away <= float(tiles[i][4]) and not _worlds.has(i):
            best = i
            nearest = away
    return best

func _path(i: int) -> String:
    var path: String = tiles[i][0]
    var world := get_parent()
    return path if path.contains("://") or world.scene_file_path.is_empty() \
        else world.scene_file_path.get_base_dir().path_join(path)

func _process(_delta: float) -> void:
    var camera := get_viewport().get_camera_3d()
    if automatic and camera:
        eye = to_local(camera.global_position)
    if _frame != Engine.get_process_frames():
        _frame = Engine.get_process_frames()
        _left = int(budget * 1000.0)
    var begin := Time.get_ticks_usec()
    _work(begin + _left)
    _left = maxi(0, _left - (Time.get_ticks_usec() - begin))

func _work(until: int) -> void:
    for i in _worlds.keys():
        if _away(i) > float(tiles[i][4]) + margin:
            _drop(i)
        elif _simple.has(i) and not _parts.has(i) and _near(i) != _worlds[i].visible:
            _show(i, not _worlds[i].visible)
    _attach(until)
    while not _old.is_empty() and Time.get_ticks_usec() < until:
        _clear()
    if _library and _job < 0 and _worlds.is_empty() and _old.is_empty():
        # Hundreds of meshes, too many to free within a frame.
        _models = _meshes(_library)
        _library = null
    while not _models.is_empty() and Time.get_ticks_usec() < until:
        _models.pop_back()
    if _job < 0:
        _job = _next()
        if _job >= 0 and ResourceLoader.load_threaded_request(_path(_job)) != OK:
            push_error("Cannot read " + str(tiles[_job][0]))
            _job = -1
            set_process(false)
    elif _task < 0:
        var state := ResourceLoader.load_threaded_get_status(_path(_job))
        if state == ResourceLoader.THREAD_LOAD_LOADED:
            var scene: PackedScene = ResourceLoader.load_threaded_get(_path(_job))
            _task = WorkerThreadPool.add_task(_build.bind(scene, eye - _place(_job)))
        elif state != ResourceLoader.THREAD_LOAD_IN_PROGRESS:
            push_error("Cannot read " + str(tiles[_job][0]))
            _job = -1
            set_process(false)
    elif WorkerThreadPool.is_task_completed(_task):
        WorkerThreadPool.wait_for_task_completion(_task)
        _task = -1
        _made.position = _place(_job)
        _worlds[_job] = _made
        var models: Variant = _made.get("library")
        if _library == null and models is PackedScene and not tiles[_job][3] is Vector2:
            _library = models
        _job = -1
    else:
        _gate.post()

func _place(i: int) -> Vector3:
    return tiles[i][5] if tiles[i].size() > 5 else Vector3.ZERO

# In a thread: nothing here is part of the scene tree yet.
func _build(scene: PackedScene, from: Vector3) -> void:
    var world: Node3D = scene.instantiate()
    # Shown as a whole, once all its parts are there.
    world.visible = false
    if world.has_method("prepare"):
        for key in _settings:
            world.set(key, _settings[key])
        world.prepare(from, _gate)
    for name in ["Grass", "Lights", "Tiles"]:
        var part := world.get_node_or_null(name)
        if part:
            match name:
                "Lights": part.prepare(world)
                "Tiles": part.prepare(_gate)
                _: part.prepare()
    # Parents come before their children.
    var parts := []
    _take(world, parts)
    parts.reverse()
    _parts[_job] = parts
    _made = world

func _take(parent: Node, parts: Array) -> void:
    for child in parent.get_children():
        parent.remove_child(child)
        child.owner = null
        parts.append([parent, child])
        # Bodies stay whole. Adding shapes one by one builds them each time.
        if child.name in [&"Collision", &"Use"] and not child is CollisionObject3D:
            _take(child, parts)

func _attach(until: int) -> void:
    for i in _parts.keys():
        if not _worlds.has(i):
            continue
        var world: Node3D = _worlds[i]
        if not world.is_inside_tree():
            add_child(world)
        var parts: Array = _parts[i]
        while not parts.is_empty():
            if Time.get_ticks_usec() >= until:
                return
            var part: Array = parts.pop_back()
            part[0].add_child(part[1])
        _parts.erase(i)
        _show(i, _near(i))
        loaded.emit(i)

func _drop(i: int) -> void:
    var world: Node3D = _worlds[i]
    _show(i, false)
    _worlds.erase(i)
    for part in _parts.get(i, []):
        _old.append(part[1])
    _parts.erase(i)
    world.set_process(false)
    _old.append(world)

func _meshes(library: PackedScene) -> Array[Mesh]:
    var list: Array[Mesh] = []
    var state := library.get_state()
    for i in state.get_node_count():
        for k in state.get_node_property_count(i):
            var value: Variant = state.get_node_property_value(i, k)
            if value is Mesh:
                list.append(value)
    return list

# Free the last branch first, one small piece at a time.
func _clear() -> void:
    var node: Node = _old[-1]
    var count := node.get_child_count()
    if count == 0:
        _old.pop_back()
        node.free()
        return
    var child := node.get_child(count - 1)
    # Shapes leave with their body, or it is built again for each.
    if child.get_child_count() > 32 and not child is CollisionObject3D:
        _old.append(child)
    else:
        child.free()

func _exit_tree() -> void:
    if _task >= 0:
        while not WorkerThreadPool.is_task_completed(_task):
            _gate.post()
            OS.delay_usec(100)
        WorkerThreadPool.wait_for_task_completion(_task)
        _task = -1
        _worlds[_job] = _made
        _job = -1
    for parts in _parts.values():
        for part in parts:
            part[1].free()
    _parts.clear()
    for node in _old:
        if not node.is_inside_tree():
            node.free()
    _old.clear()
    for world: Node3D in _worlds.values():
        if not world.is_inside_tree():
            world.free()
