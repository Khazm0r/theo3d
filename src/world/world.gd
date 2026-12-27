extends Node3D
## One MultiMesh per spatial batch. Only the mesh reference changes with LOD.
## The fixed collision shapes stay active, including outside the visual cutoff.

@export var library: PackedScene
@export var eye: Vector3
@export var cutoff: float
@export var levels: Array
@export var batches: Array
@export var placements: PackedFloat32Array
@export var automatic := true
## Set only in a standalone inspection scene. Keep normal game LOD by default.
@export var full_detail := false
@export var river_preview: ShaderMaterial
## Fine structure of stone, wood, plaster and metal, drawn by one shader
## without textures. Switch it off for materials of your own.
@export var surfaces := true
## Your own materials by name, for example {"ThWall": preload("wall.tres")}.
@export var materials: Dictionary
@export var details: Dictionary
@export var surface: Shader
## Only read by earlier versions of this file.
@export var finishes: Dictionary
## Nothing is drawn behind closed walls. Switches on the occlusion culling of
## the viewport this scene is in, set it before the scene enters the tree.
@export var hide_rooms := true
## Large faces of walls and floors by the number of the model.
@export var occluders: Dictionary
## A thing disappears at this many times its own size, 0 never. 300 is about
## four pixels in Full HD.
@export var small := 300.0
## Moving water. Switch it off for the plain colours of the library.
@export var water := true
## Your own material for all water, instead of the one of the scene.
@export var water_material: Material
@export var waters: Dictionary
## Seven numbers for each fall: foot, direction, half width and height.
@export var sprays: PackedFloat32Array
## Materials for grounds made of soils, by the name of the material.
@export var grounds: Dictionary
## Place of this area in a larger world. Its patterns begin there, wherever the
## game puts the scene.
@export var origin := Vector3.ZERO
## Buildings far away are drawn as one simple model: its number, the middle and
## radius of the building, its place and turn.
@export var homes: Array
## Metres from a building at which a model with fine edges stands in for its
## hundred parts, 0 never. Its doors stay things to use.
@export var middle := 0.0
## One body casts the shadow of a whole building. These batches are not in it:
## lamps, small things and the furniture, which cast their own close by.
@export var bare: PackedInt32Array
## Models in the open and their levels with a body for the shadow, which has
## one surface instead of many.
@export var casts: PackedInt32Array
## Metres from a building at which it does, 0 never.
@export var reach := 0.0
## Open windows of distant buildings show a pretended room with its lamp,
## computed by one shader, instead of a dark hole.
@export var windows := true
@export var rooms: Array
@export var room: Shader
## In the scene of a tile: simple forms and the metres from which on they are
## drawn. The main scene shows the same in place of a tile that is not loaded.
@export var distant: PackedScene
@export var afar := 0.0
## Models with a flame of `Lights`, in the scene of a tile. Their body must
## not hide the light.
@export var bearers: PackedInt32Array
## Metres at which small stones of a way give way to the ground below them, by
## the number of the model.
@export var ends: Dictionary
## Models that keep their form in the distance: fields and the ground below.
@export var dense: PackedInt32Array
## Distant trees of the same model share one draw over several chunks. Without
## it a wide forest costs the processor thousands of draw calls.
@export var gather := true
var draws: Array[MultiMeshInstance3D] = []
var _houses: Array[MeshInstance3D] = []
var _own: Array = []
var _shades: Array[MeshInstance3D] = []
# Metres at which the shadow of a batch ends, and materials by what they show.
var _dim := PackedFloat32Array()
# Bodies for the shadow by model and level, and the draws of them by batch.
var _bodies := {}
var _twins := {}
var _same := {}
# The pretended rooms of each building, or null.
var _behind: Array[MultiMeshInstance3D] = []
var _pretended: Array[MultiMeshInstance3D] = []
# Their walls by number.
var _box := {}
var _tints := {}
var _lamps: Node
var _lit := []
## Doors and other things to use of each building.
var _things := {}
## The step each batch waits for, one list entry per batch.
var _wait := PackedInt32Array()
var active := PackedInt32Array()
var _models: Array = []
## Metres of the squares in which distant trees are drawn together, and the
## distance from which on a level counts as distant.
const WOOD := 128.0
const WOODS := 100.0
## Metres at which furniture stops to cast a shadow, and the same for things
## in the open as a multiple of their size.
const INDOORS := 8.0
const SHADE := 100.0
## Metres that the camera goes between two changes. Each one lets the engine
## draw the shadows of the lamps around it anew, so all come at once.
const PACE := 1.0
var _woods: Array[Dictionary] = []
# The wood of a batch, the batches it draws now and the woods to renew.
var _wood_of := {}
var _lent := {}
var _stale := {}
var _centers := PackedVector3Array()
## Way of the camera so far. A batch is looked at again only when the camera has
## moved far enough to change it: by quarters of a metre, or in each frame.
var _last := Vector3.INF
var _moved := 0.0
var _seen := 0
var _due := {}
var _soon: Array[int] = []
var _rules := []
var _work: Array[int] = []
var _made := false
var _walls := false
# The only scene with this library. Its meshes need no copy, for which the
# graphics card would have to stop and hand them back.
var _alone := false
var _gate: Semaphore
var _portion := 0

func _ready() -> void:
    if full_detail and RenderingServer.get_current_rendering_method() == "gl_compatibility":
        for child in get_children():
            if child is Light3D and child.has_meta("theo_compat_energy"):
                child.light_energy = float(child.get_meta("theo_compat_energy"))
    if not _made:
        prepare(eye)
    for soil in grounds.values():
        if soil is ShaderMaterial:
            soil.set_shader_parameter("origin", global_position - origin)
    if _walls:
        get_viewport().use_occlusion_culling = true

## Build everything that needs no scene tree. A thread can do this before the
## world is added, with the place from which the camera will see it.
func prepare(camera: Vector3, gate: Semaphore = null) -> void:
    _made = true
    _alone = gate != null
    _gate = gate
    var resources := library.instantiate()
    var simple: Node = distant.instantiate() if distant else null
    var used := {}
    for batch in batches:
        used[int(batch[0])] = true
    var things: Array[Node] = []
    if has_node("Use"):
        things = get_node("Use").get_children()
    for thing in things:
        for part in thing.get_children():
            for i in part.get_meta("theo_models", []):
                used[i] = true
    for i in levels.size():
        var meshes: Array[Mesh] = []
        if not used.has(i):
            # Another tile shows it.
            _models.append(meshes)
            continue
        for j in levels[i].size():
            var key := "P%03dL%d" % [i, j]
            var item := resources.find_child(key, true, false) as MeshInstance3D
            if item == null or item.mesh == null:
                resources.free()
                push_error("Missing mesh " + key)
                return
            var mesh := _dress(item.mesh)
            if surfaces and not grounds.is_empty():
                mesh = _soil(mesh)
            if water and not waters.is_empty():
                mesh = _flow(mesh, mesh != item.mesh)
            meshes.append(mesh)
        var form := _form(simple, "G%03d" % i)
        if form:
            # It takes the place of all levels behind it.
            var limits: Array = levels[i].filter(func(limit): return float(limit) < afar)
            meshes.resize(limits.size())
            meshes.append(form)
            limits.append(afar)
            levels[i] = limits
        _models.append(meshes)
        _rest(4)
    for k in range(0, casts.size(), 2):
        var body := resources.find_child("D%03dL%d" % [casts[k], casts[k + 1]], true, false) as MeshInstance3D
        if body:
            _bodies[Vector2i(casts[k], casts[k + 1])] = body.mesh
        _rest(1)
    var shaded: bool = not homes.is_empty() and homes[0].size() > 10
    for i in homes.size():
        var item := resources.find_child("F%03d" % int(homes[i][0]), true, false) as MeshInstance3D
        if item == null or item.mesh == null:
            continue
        var home: Array = homes[i]
        var house := MeshInstance3D.new()
        house.name = "Home%d" % i
        house.mesh = _dress(item.mesh)
        house.position = Vector3(home[5], home[6], home[7])
        house.rotation.y = deg_to_rad(home[8])
        house.visible = false
        var form := _form(simple, "E%03d" % int(home[0]))
        if form:
            house.set_meta("near", house.mesh)
            house.set_meta("simple", form)
        if shaded:
            house.set_meta("far", house.mesh)
            var fine := resources.find_child("N%03d" % int(home[9]), true, false) as MeshInstance3D
            house.set_meta("middle", _dress(fine.mesh))
            house.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
            var shade := MeshInstance3D.new()
            shade.name = "Shade%d" % i
            shade.mesh = (resources.find_child("S%03d" % int(home[10]), true, false) as MeshInstance3D).mesh
            shade.transform = house.transform
            shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
            shade.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
            add_child(shade)
            _shades.append(shade)
        add_child(house)
        _rest(1)
        _houses.append(house)
        _own.append([])
    if _houses.size() != homes.size():
        homes = []
        shaded = false
    if windows and room and not homes.is_empty():
        _furnish()
    resources.free()
    if simple:
        simple.free()
    if water and water_material == null and not waters.is_empty():
        _fill()
    for batch in batches:
        var draw := MultiMeshInstance3D.new()
        draw.name = "Batch%d" % draws.size()
        var instances := MultiMesh.new()
        instances.transform_format = MultiMesh.TRANSFORM_3D
        instances.use_custom_data = not details.is_empty()
        instances.mesh = _models[int(batch[0])][0]
        instances.instance_count = int(batch[2])
        instances.buffer = _buffer(draws.size())
        if full_detail:
            draw.lod_bias = 128.0
        elif small > 0.0:
            _fade(draw, instances, batch)
        if int(batch[0]) in dense and not full_detail:
            draw.lod_bias = 24.0
        if instances.mesh.has_meta("theo_water"):
            # Light passes through and waves leave the box of the mesh.
            draw.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
            draw.extra_cull_margin = 2.0
        if int(batch[0]) in bearers:
            _bear(draw)
        draw.multimesh = instances
        add_child(draw)
        _dim.append(_shadow(draw, batch, shaded))
        if not is_inf(_dim[-1]) and batch.size() < 8:
            _pair(draw, int(batch[0]))
        draws.append(draw)
        _centers.append(Vector3(batch[3], batch[4], batch[5]))
        active.append(-2)
        _wait.append(-1)
        if batch.size() > 7 and not homes.is_empty():
            _own[int(batch[7])].append(draws.size() - 1)
        _rest(1)
    _plant()
    for thing in things:
        for part in thing.get_children():
            if part.has_meta("theo_models"):
                _equip(part)
        # A game may have put its own script there.
        var home := int(thing.get("home")) if thing.get("home") != null else -1
        if home >= 0 and not homes.is_empty():
            if not _things.has(home):
                _things[home] = []
            _things[home].append(thing)
        _rest(1)
    if hide_rooms and not occluders.is_empty() and not OS.has_feature("web"):
        _hide()
    select_local(camera)

# All copies at once: three rows of the transform, then the first place,
# which patterns keep so that they stay still on moving copies.
func _buffer(batch: int) -> PackedFloat32Array:
    var data := PackedFloat32Array()
    for i in int(batches[batch][2]):
        var k := 5 * (int(batches[batch][1]) + i)
        var turn := deg_to_rad(placements[k+3])
        var c := cos(turn) * placements[k+4]
        var s := sin(turn) * placements[k+4]
        data.append_array([c, 0.0, s, placements[k], 0.0, placements[k+4], 0.0, placements[k+1],
            -s, 0.0, c, placements[k+2]])
        if not details.is_empty():
            data.append_array([placements[k], -placements[k+2], placements[k+1], turn])
    return data

# A second draw of a batch, only for its shadow.
func _pair(draw: MultiMeshInstance3D, model: int) -> void:
    var body: Mesh
    for level in levels[model].size():
        body = _bodies.get(Vector2i(model, level), body)
    if body == null:
        return
    var twin := MultiMeshInstance3D.new()
    twin.name = "Shadow%d" % draws.size()
    twin.multimesh = MultiMesh.new()
    twin.multimesh.transform_format = MultiMesh.TRANSFORM_3D
    twin.multimesh.use_custom_data = draw.multimesh.use_custom_data
    twin.multimesh.mesh = body
    twin.multimesh.instance_count = draw.multimesh.instance_count
    twin.multimesh.buffer = _buffer(draws.size())
    twin.layers = draw.layers
    twin.lod_bias = draw.lod_bias
    twin.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
    twin.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
    twin.visible = false
    add_child(twin)
    _twins[draws.size()] = twin

# Metres at which the shadow of a batch ends.
func _shadow(draw: MultiMeshInstance3D, batch: Array, shaded: bool) -> float:
    if draw.cast_shadow == GeometryInstance3D.SHADOW_CASTING_SETTING_OFF:
        return INF
    if shaded and batch.size() > 7:
        return INDOORS if draws.size() in bare else 0.0
    var most := 0.0
    for i in int(batch[2]):
        most = maxf(most, placements[5 * (int(batch[1]) + i) + 4])
    return maxf(SHADE * most * draw.multimesh.mesh.get_aabb().size.length(), INDOORS)

# The leaf of a door or a flame, drawn like a batch with a single copy.
func _equip(part: Node3D) -> void:
    var place: Array = part.get_meta("theo_place")
    for i in part.get_meta("theo_models"):
        for j in _models[i].size():
            var instances := MultiMesh.new()
            instances.transform_format = MultiMesh.TRANSFORM_3D
            instances.use_custom_data = not details.is_empty()
            instances.mesh = _models[i][j]
            instances.instance_count = 1
            instances.set_instance_transform(0, Transform3D(Basis.from_scale(Vector3.ONE * float(place[1])), place[0]))
            if instances.use_custom_data:
                instances.set_instance_custom_data(0, Color(place[2], place[3], place[4], place[5]))
            var draw := MultiMeshInstance3D.new()
            draw.multimesh = instances
            var end := cutoff
            if small > 0.0:
                end = minf(end, small * instances.mesh.get_aabb().size.length() * float(place[1]))
            if full_detail:
                draw.lod_bias = 128.0
                draw.visible = j == 0
            else:
                draw.visibility_range_begin = float(levels[i][j])
                draw.visibility_range_end = minf(end, float(levels[i][j + 1])) if j + 1 < levels[i].size() else end
            if i in bearers:
                _bear(draw)
            part.add_child(draw)

# What a thread hands to the renderer is done at the start of the next frame.
# Small portions keep that frame short: the gate opens once per frame.
func _rest(work: int) -> void:
    _portion += work
    if _gate == null or _portion < 16:
        return
    _portion = 0
    while _gate.try_wait():
        pass
    _gate.wait()

func _form(simple: Node, key: String) -> Mesh:
    var item := simple.find_child(key, true, false) as MeshInstance3D if simple else null
    return item.mesh if item else null

func _dress(shared: Mesh) -> Mesh:
    var mesh := shared
    # Instances share the import. The first one keeps its materials there.
    var known := mesh.has_meta("theo_materials")
    var first: Array = mesh.get_meta("theo_materials", [])
    for k in mesh.get_surface_count():
        if not known:
            first.append(mesh.surface_get_material(k))
        var wanted := _finish(first[k])
        if wanted != mesh.surface_get_material(k):
            if known and mesh == shared:
                mesh = mesh.duplicate() as Mesh
            mesh.surface_set_material(k, wanted)
    if not known:
        mesh.set_meta("theo_materials", first)
    if river_preview:
        for k in mesh.get_surface_count():
            var mat := mesh.surface_get_material(k)
            if mat and mat.resource_name == "ThWater":
                # Preserve the shared import for other scene instances.
                if mesh == shared:
                    mesh = mesh.duplicate() as Mesh
                mesh.surface_set_material(k, river_preview)
    return mesh

## One box per room without floor and ceiling, seen through the windows.
func _furnish() -> void:
    var lists := []
    for i in homes.size():
        lists.append([])
    for row: Array in rooms:
        lists[int(row[0])].append(row)
    for i in homes.size():
        _behind.append(null)
        if lists[i].is_empty():
            continue
        var node := pretend(lists[i])
        node.name = "Rooms%d" % i
        node.transform = _houses[i].transform
        node.visible = false
        add_child(node)
        _behind[i] = node
        _rest(1)

## The boxes of these rooms, all in the colours of the first. `Tiles` shows
## those of buildings that are not loaded.
func pretend(list: Array) -> MultiMeshInstance3D:
    var kinds := {}
    for row: Array in list:
        var sides := int(row[26]) if row.size() > 26 else 4
        if not kinds.has(sides):
            kinds[sides] = []
        kinds[sides].append(row)
    var first: MultiMeshInstance3D = null
    for sides: int in kinds:
        var node := _boxes(kinds[sides], sides, list[0].slice(17, 26))
        if first:
            first.add_child(node)
        else:
            first = node
    return first

# Rooms with this many walls.
func _boxes(list: Array, sides: int, colors: Array) -> MultiMeshInstance3D:
    if not _box.has(sides):
        _box[sides] = _sides(sides)
    var boxes := MultiMesh.new()
    boxes.transform_format = MultiMesh.TRANSFORM_3D
    boxes.use_colors = true
    boxes.use_custom_data = true
    boxes.mesh = _box[sides]
    boxes.instance_count = list.size()
    for k in list.size():
        var row: Array = list[k]
        var turn := Basis(Vector3.UP, deg_to_rad(row[4])) * Basis.from_scale(Vector3(row[5], row[6], row[7]))
        boxes.set_instance_transform(k, Transform3D(turn, Vector3(row[1], row[2], row[3])))
        boxes.set_instance_color(k, Color(row[8], row[9], row[10], row[11]))
        boxes.set_instance_custom_data(k, Color(row[12], row[13], row[14], row[16] + row[15]))
    var node := MultiMeshInstance3D.new()
    node.multimesh = boxes
    node.material_override = _tint(colors, sides)
    node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
    node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
    # The holes in the walls are too small for the culling behind them.
    node.ignore_occlusion_culling = true
    node.set_meta("rooms", list)
    _pretended.append(node)
    return node

func _sides(count: int) -> ArrayMesh:
    var points := PackedVector3Array()
    var normals := PackedVector3Array()
    var wide := tan(PI / count)
    for k in count:
        var side := Vector3.BACK.rotated(Vector3.UP, TAU * k / count)
        var right := Vector3.UP.cross(side) * wide
        for c: Vector2 in [Vector2(-0.5, 0), Vector2(-0.5, 1), Vector2(0.5, 1), Vector2(-0.5, 0), Vector2(0.5, 1), Vector2(0.5, 0)]:
            points.append(0.5 * side + c.x * right + c.y * Vector3.UP)
            normals.append(side)
    var data := []
    data.resize(Mesh.ARRAY_MAX)
    data[Mesh.ARRAY_VERTEX] = points
    data[Mesh.ARRAY_NORMAL] = normals
    var walls := ArrayMesh.new()
    walls.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
    return walls

# Buildings of the same kind share a material.
func _tint(colors: Array, sides: int) -> ShaderMaterial:
    var key := str(sides, colors)
    if not _tints.has(key):
        var made := ShaderMaterial.new()
        made.shader = room
        # Before the panes of the windows.
        made.render_priority = -1
        made.set_shader_parameter("grey", Color(0.5, 0.5, 0.5))
        made.set_shader_parameter("sides", sides)
        for i in 3:
            made.set_shader_parameter(["walls", "ground", "above"][i], Vector3(colors[3 * i], colors[3 * i + 1], colors[3 * i + 2]))
        _tints[key] = made
    return _tints[key]

# Metres from a building at which its pretended rooms have replaced the real
# ones: before the lamps go out, and before the simple model comes.
func _change() -> float:
    var end := minf(60.0, middle if middle > 0.0 else reach)
    return minf(end, float(_lamps.distance)) if _lamps and _lamps != self else end

## The pretended rooms follow the settings and switches of `Lights`.
func _shine() -> void:
    if _lamps == null:
        var world: Node = self
        # The lamps of a tile stand in the main scene.
        while world and not (world.has_node("Lights") and world.get_node("Lights").has_method("dark")):
            world = world.get_parent()
        _lamps = world.get_node("Lights") if world else self
    var own := _lamps != self
    var now := [_lamps.energy if own and _lamps.enabled else 0.0, _lamps.changes if own else 0, _change(), windows]
    if now == _lit:
        return
    if _lit.is_empty() or now[1] != _lit[1]:
        _darken(_lamps.dark() if own else PackedVector3Array())
    _lit = now
    if _behind.is_empty():
        # They stand in for tiles that are not loaded.
        for node in _pretended:
            node.visible = windows
    for made: ShaderMaterial in _tints.values():
        made.set_shader_parameter("lamps", now[0])
        made.set_shader_parameter("reach", Vector2(0.8 * now[2], now[2]))

func _darken(places: PackedVector3Array) -> void:
    for node in _pretended:
        var list: Array = node.get_meta("rooms")
        for k in list.size():
            var row: Array = list[k]
            var turn := Basis(Vector3.UP, deg_to_rad(row[4]))
            var at := node.transform * (Vector3(row[1], row[2], row[3]) + turn * Vector3(row[8], row[9], row[10]))
            var on := true
            for p in places:
                on = on and p.distance_squared_to(at) > 0.01
            # A range of 0 leaves only the light of the other lamps.
            node.multimesh.set_instance_color(k, Color(row[8], row[9], row[10], row[11] if on else 0.0))

## A batch that never casts a shadow.
func unshade(i: int) -> void:
    draws[i].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
    _dim[i] = INF

func _bear(draw: MultiMeshInstance3D) -> void:
    # Godot 4.4 or later. Lamps leave this layer out of their shadows.
    if ClassDB.class_has_method("Light3D", "set_shadow_caster_mask"):
        draw.layers = 1 << 19
    else:
        draw.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

func _fade(draw: MultiMeshInstance3D, instances: MultiMesh, batch: Array) -> void:
    var most := 0.0
    for i in instances.instance_count:
        most = maxf(most, placements[5 * (int(batch[1]) + i) + 4])
    var size := instances.mesh.get_aabb().size.length() * most
    var end := small * size + float(batch[6])
    if end < cutoff:
        draw.visibility_range_end = end

## One occluder for all walls. It has the same faces as the walls themselves,
## so doors and windows stay open.
func _hide() -> void:
    var points := PackedVector3Array()
    for batch in batches:
        var list: Array = occluders.get(str(batch[0]), [])
        if list.is_empty():
            continue
        var faces := PackedVector3Array()
        for i in range(0, list.size(), 3):
            faces.append(Vector3(list[i], list[i + 1], list[i + 2]))
        for i in int(batch[2]):
            var k := 5 * (int(batch[1]) + i)
            var turn := Basis(Vector3.UP, deg_to_rad(placements[k+3])).scaled(Vector3.ONE * placements[k+4])
            points.append_array(Transform3D(turn, Vector3(placements[k], placements[k+1], placements[k+2])) * faces)
    var walls := ArrayOccluder3D.new()
    walls.set_arrays(points, PackedInt32Array(range(points.size())))
    var node := OccluderInstance3D.new()
    node.name = "Walls"
    node.occluder = walls
    add_child(node)
    _walls = true

func _soil(mesh: Mesh) -> Mesh:
    var own := mesh
    for k in mesh.get_surface_count():
        var mat := mesh.surface_get_material(k)
        if mat and grounds.has(mat.resource_name):
            # Preserve the shared import for other scene instances.
            if own == mesh and not _alone:
                own = mesh.duplicate() as Mesh
            own.surface_set_material(k, grounds[mat.resource_name] as ShaderMaterial)
    return own

## The material to show in place of the imported `mat`.
func _finish(mat: Material) -> Material:
    if mat == null:
        return mat
    var id := mat.resource_name
    if materials.has(id):
        return materials[id]
    var plain := mat as BaseMaterial3D
    if not surfaces or surface == null or plain == null or not details.has(id):
        return mat
    var values: Dictionary = details[id]
    # A baked or painted material already has its structure.
    var textured := int(values.get("channels", 0)) % 2 == 1
    if plain.normal_texture or plain.roughness_texture or (plain.albedo_texture and not textured):
        return mat
    # Copies of the scene use the same material.
    if plain.has_meta("theo_made") and plain.get_meta("theo_values") == values:
        return plain.get_meta("theo_made")
    # Every model brings its own, though most are equal. The renderer has less
    # to change between two draws of the same one.
    var look := [id, plain.albedo_color, plain.metallic, plain.roughness, plain.emission_enabled,
        plain.emission, plain.emission_energy_multiplier, plain.albedo_texture]
    if _same.has(look):
        plain.set_meta("theo_made", _same[look])
        plain.set_meta("theo_values", values)
        return _same[look]
    var made := ShaderMaterial.new()
    made.resource_name = id
    made.set_meta("theo_surface", true)
    made.shader = surface
    made.set_shader_parameter("albedo", plain.albedo_color)
    made.set_shader_parameter("grey", Color(0.5, 0.5, 0.5))
    made.set_shader_parameter("metallic", plain.metallic)
    made.set_shader_parameter("roughness", plain.roughness)
    if textured:
        made.set_shader_parameter("albedo_texture", plain.albedo_texture)
    if plain.emission_enabled:
        var glow := plain.emission.srgb_to_linear() * plain.emission_energy_multiplier
        made.set_shader_parameter("emission", Vector3(glow.r, glow.g, glow.b))
    for key in values:
        var v = values[key]
        if v is Array:
            match v.size():
                2: v = Vector2(v[0], v[1])
                3: v = Vector3(v[0], v[1], v[2])
                4: v = Vector4(v[0], v[1], v[2], v[3])
        made.set_shader_parameter(key, v)
    _same[look] = made
    plain.set_meta("theo_made", made)
    plain.set_meta("theo_values", values)
    return made

## True as soon as all surfaces show their final pattern.
func settled() -> bool:
    var tiles := get_node_or_null("Tiles")
    return is_node_ready() and _work.is_empty() and (tiles == null or tiles.settled())

## A copy of the mesh with the materials of the water.
func _flow(mesh: Mesh, own: bool) -> Mesh:
    for k in mesh.get_surface_count():
        var mat := mesh.surface_get_material(k)
        if mat == null or not waters.has(mat.resource_name):
            continue
        if not own:
            mesh = mesh.duplicate() as Mesh
            own = true
        mesh.set_meta("theo_water", true)
        mesh.surface_set_material(k, water_material if water_material and not (mat.resource_name.ends_with("Lava") or mat.resource_name.ends_with("Smoke")) else waters[mat.resource_name])
    return mesh

## Ripples, foam and spray. Only Forward+ reads the screen behind the water.
func _fill() -> void:
    var lite := RenderingServer.get_current_rendering_method() != "forward_plus"
    var picture := ImageTexture.create_from_image(_plain(Color(0.5, 0.5, 0.4)))
    for mat: ShaderMaterial in waters.values():
        if lite and not mat.shader.code.contains("#define LITE"):
            mat.shader.code = mat.shader.code.replace("//LITE", "#define LITE")
        mat.set_shader_parameter("ripples", picture)
    _work.append(WorkerThreadPool.add_task(_ripple.bind(picture)))
    for i in range(0, sprays.size(), 7):
        _spray(i, lite)

static func _plain(color: Color) -> Image:
    var pixel := Image.create(1, 1, false, Image.FORMAT_RGB8)
    pixel.fill(color)
    return pixel

static func _ripple(picture: ImageTexture) -> void:
    var noise := FastNoiseLite.new()
    noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
    noise.frequency = 6.0 / 256.0
    noise.fractal_octaves = 4
    noise.domain_warp_enabled = true
    noise.domain_warp_amplitude = 14.0
    noise.domain_warp_frequency = 5.0 / 256.0
    var slope := noise.get_seamless_image(256, 256)
    slope.bump_map_to_normal_map(5.0)
    slope.convert(Image.FORMAT_RGB8)
    # Threads of foam between dark cells.
    noise.seed = 7
    noise.fractal_type = FastNoiseLite.FRACTAL_RIDGED
    noise.frequency = 5.0 / 256.0
    var foam := noise.get_seamless_image(256, 256)
    foam.convert(Image.FORMAT_RGB8)
    var data := slope.get_data()
    var other := foam.get_data()
    for i in range(2, data.size(), 3):
        data[i] = other[i]
    var image := Image.create_from_data(256, 256, false, Image.FORMAT_RGB8, data)
    image.generate_mipmaps()
    picture.set_image.call_deferred(image)

func _spray(i: int, lite: bool) -> void:
    var half := sprays[i + 5]
    var high := sqrt(sprays[i + 6])
    var ahead := Vector3(sprays[i + 3], 0.0, sprays[i + 4]).normalized()
    var soft := GradientTexture2D.new()
    soft.fill = GradientTexture2D.FILL_RADIAL
    soft.fill_from = Vector2(0.5, 0.5)
    soft.fill_to = Vector2(0.98, 0.5)
    soft.width = 64
    soft.height = 64
    soft.gradient = Gradient.new()
    soft.gradient.set_color(0, Color(1, 1, 1, 1))
    soft.gradient.set_color(1, Color(1, 1, 1, 0))
    for mist in [true, false]:
        var cloud := CPUParticles3D.new()
        cloud.name = ("Mist%d" if mist else "Drops%d") % (i / 7)
        var count := (7.0 if mist else 26.0) * half * (0.5 if lite else 1.0)
        cloud.amount = clampi(int(count), 4, 90)
        cloud.lifetime = 2.2 if mist else 0.55 * high
        cloud.preprocess = cloud.lifetime
        cloud.emission_shape = CPUParticles3D.EMISSION_SHAPE_BOX
        cloud.emission_box_extents = Vector3(0.94 * half, 0.03, 0.12)
        cloud.direction = Vector3(0, 1.0 if mist else 2.4, -1)
        cloud.spread = 24.0
        cloud.initial_velocity_min = 0.1 * high if mist else 0.7 * high
        cloud.initial_velocity_max = 0.35 * high if mist else 1.9 * high
        cloud.gravity = Vector3(0, 0.03, 0) if mist else Vector3(0, -7.0, 0)
        cloud.scale_amount_min = 0.35 * high if mist else 0.012
        cloud.scale_amount_max = 0.9 * high if mist else 0.034
        var fade := Gradient.new()
        fade.set_color(0, Color(1, 1, 1, 0.0 if mist else 0.8))
        fade.set_color(1, Color(1, 1, 1, 0.0))
        if mist:
            fade.add_point(0.25, Color(1, 1, 1, 0.13))
        cloud.color_ramp = fade
        var quad := QuadMesh.new()
        var mat := StandardMaterial3D.new()
        mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
        mat.shading_mode = BaseMaterial3D.SHADING_MODE_PER_VERTEX
        mat.specular_mode = BaseMaterial3D.SPECULAR_DISABLED
        mat.vertex_color_use_as_albedo = true
        mat.albedo_texture = soft
        mat.albedo_color = Color(0.93, 0.96, 0.97)
        mat.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
        mat.billboard_keep_scale = true
        quad.material = mat
        cloud.mesh = quad
        cloud.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
        cloud.position = Vector3(sprays[i], sprays[i + 1] + 0.04, sprays[i + 2])
        cloud.basis = Basis.looking_at(ahead, Vector3.UP)
        add_child(cloud)

## The water at a position in the world: "level", "depth" of the bed below
## it, "flow" in metres per second and "area". Empty on dry land.
func water_at(point: Vector3) -> Dictionary:
    var local := to_local(point)
    for area in get_children():
        if not area is Area3D or not area.has_meta("water"):
            continue
        var info: Dictionary = area.get_meta("water")
        var p := (local - Vector3(info["at"])).rotated(Vector3.UP, -float(info["yaw"]))
        var frame: Rect2 = info["frame"]
        var spot := Vector2(p.x, p.z)
        # The open sea is the same everywhere beyond its map.
        if spot.y > -float(info["far"]):
            spot.y = maxf(spot.y, frame.position.y)
        if not frame.has_point(spot):
            continue
        var map: Image = info["map"]
        var uv := (spot - frame.position) / frame.size * Vector2(map.get_size())
        var pixel := map.get_pixel(mini(int(uv.x), map.get_width() - 1), mini(int(uv.y), map.get_height() - 1))
        var depth := pixel.r * pixel.r * float(info["depth"])
        if depth < 0.01:
            continue
        var level := float(info["level"])
        if info["kind"] == "river":
            level += pixel.g * float(info["rise"])
        var flow := Vector3(pixel.b * 2.0 - 1.0, 0.0, pixel.a * 2.0 - 1.0) * float(info["speed"])
        var top := to_global(Vector3(local.x, level, local.z)).y
        return {"level": top, "depth": depth, "area": area,
            "flow": global_basis.orthonormalized() * flow.rotated(Vector3.UP, float(info["yaw"]))}
    return {}

func _exit_tree() -> void:
    for task in _work:
        WorkerThreadPool.wait_for_task_completion(task)
    _work.clear()

func _setting() -> Array:
    return [cutoff, full_detail, reach, middle, windows, _change(), gather]

func select_local(camera: Vector3) -> void:
    if draws.size() != batches.size():
        return
    var rules := _setting()
    var fresh := rules != _rules or not _last.is_finite()
    if not fresh and camera == _last:
        return
    var list: Array[int] = []
    if fresh:
        _due.clear()
        # Buildings first, they decide about their batches.
        list.assign(range(-homes.size(), batches.size()))
        _wait.fill(-1)
    else:
        _moved += camera.distance_to(_last)
        list = _soon
        var now := int(_moved * 4.0)
        # After a jump there are fewer lists than steps.
        var steps: Array = range(_seen + 1, now + 1) if now - _seen < _due.size() else _due.keys()
        for step in steps:
            if step <= now and _due.has(step):
                for i in _due[step]:
                    if i < 0 or _wait[i] == step:
                        list.append(i)
                _due.erase(step)
        _seen = now
    _rules = rules
    _last = camera
    _soon = []
    var k := 0
    # A building that comes near adds its batches behind.
    while k < list.size():
        var i := list[k]
        k += 1
        var slack := _select(i, camera) if i >= 0 else _house(-1 - i, camera, list, fresh)
        if is_inf(slack):
            continue
        # A little early, so that rounding never makes a change late.
        var step := int((_moved + slack - 0.001) * 4.0)
        if i >= 0:
            _wait[i] = step
        if step <= _seen:
            _soon.append(i)
        elif _due.has(step):
            _due[step].append(i)
        else:
            _due[step] = [i]
    for wood in _stale:
        _renew(_woods[wood])
    _stale.clear()

## Draw a building as one model or as its parts.
func _house(i: int, camera: Vector3, list: Array[int], fresh: bool) -> float:
    var home: Array = homes[i]
    var house := _houses[i]
    var distance := maxf(camera.distance_to(Vector3(home[1], home[2], home[3])) - float(home[4]), 0.0)
    # The pretended rooms must be there before the real ones go.
    var far := not full_detail and reach > 0.0 and distance >= reach + PACE
    var fine := not full_detail and not far and middle > 0.0 and distance >= middle + PACE and house.has_meta("middle")
    var was := int(house.get_meta("one", 0))
    var now := 2 if far else (1 if fine else 0)
    if now > 0:
        for j in _own[i] if fresh or was == 0 else []:
            draws[j].visible = false
            active[j] = -1
            _wait[j] = -1
    elif was > 0 and not fresh:
        list.append_array(_own[i])
    if fresh or now != was:
        for thing in _things.get(i, []):
            thing.visible = not far
            for part in thing.get_children():
                for draw in part.get_children():
                    # The body of the building has no doors.
                    if draw is MultiMeshInstance3D and draw.layers == 1:
                        draw.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if now == 0 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
        if house.has_meta("middle"):
            house.mesh = house.get_meta("middle" if fine else "far")
    if house.has_meta("middle"):
        _shades[i].visible = not full_detail and distance < cutoff
    house.set_meta("one", now)
    house.visible = now > 0 and distance < cutoff
    var slack := minf(absf(distance - reach - PACE), absf(distance - cutoff))
    if middle > 0.0:
        slack = minf(slack, absf(distance - middle - PACE))
    if not _behind.is_empty() and _behind[i]:
        # Its rooms are at most this much further away than the building.
        var start := 0.8 * _change() - 2.0 * float(home[4]) - PACE
        _behind[i].visible = windows and not full_detail and reach > 0.0 and distance >= start and distance < cutoff
        slack = minf(slack, absf(distance - start))
    if house.has_meta("simple"):
        if far:
            house.mesh = house.get_meta("simple" if distance >= afar else "near")
        slack = minf(slack, absf(distance - afar))
    return slack

## Detail of one batch. Returns how far the camera can move without a change.
func _select(i: int, camera: Vector3) -> float:
    var batch: Array = batches[i]
    if batch.size() > 7 and not homes.is_empty() and int(_houses[int(batch[7])].get_meta("one", 0)) > 0:
        return INF
    var model := int(batch[0])
    var distance := maxf(camera.distance_to(_centers[i]) - float(batch[6]), 0.0)
    var limits: Array = levels[model]
    var end := minf(cutoff, float(ends.get(model, cutoff)))
    var slack := absf(distance - end)
    if not is_inf(_dim[i]) and _dim[i] > 0.0:
        slack = minf(slack, absf(distance - _dim[i]))
    for limit in limits:
        if float(limit) > 0.0:
            slack = minf(slack, absf(distance - float(limit)))
    var level := -1
    if full_detail:
        level = 0
    elif distance < end:
        level = 0
        while level + 1 < limits.size() and distance >= float(limits[level + 1]):
            level += 1
    if not is_inf(_dim[i]):
        var dark := full_detail or distance < _dim[i]
        if _twins.has(i):
            var twin: MultiMeshInstance3D = _twins[i]
            var body: Mesh = _bodies.get(Vector2i(model, level))
            twin.visible = dark and body != null
            if twin.visible:
                # Even the same mesh would make the renderer look at it anew.
                if twin.multimesh.mesh != body:
                    twin.multimesh.mesh = body
                dark = false
        if dark != (draws[i].cast_shadow == GeometryInstance3D.SHADOW_CASTING_SETTING_ON):
            draws[i].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if dark else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
    var wood := int(_wood_of.get(i, -1))
    var lent: bool = gather and wood >= 0 and level >= 0 and float(limits[level]) >= WOODS
    if active[i] != level or lent != _lent.has(i):
        if level >= 0:
            draws[i].multimesh.mesh = _models[model][level]
        draws[i].visible = level >= 0 and not lent
        if lent or _lent.has(i):
            _stale[wood] = true
        if lent:
            _lent[i] = level
        else:
            _lent.erase(i)
        active[i] = level
    return slack

# Batches of the same plant in one square.
func _plant() -> void:
    var squares := {}
    for i in batches.size():
        var model := int(batches[i][0])
        # Small plants end at a distance of their own.
        if batches[i].size() > 7 or draws[i].visibility_range_end > 0.0 or ends.has(model) or model in dense \
                or levels[model].is_empty() or float(levels[model][-1]) < WOODS or not _grown(_models[model][0]):
            continue
        var key := Vector3i(floori(_centers[i].x / WOOD), model, floori(_centers[i].z / WOOD))
        if not squares.has(key):
            squares[key] = []
        squares[key].append(i)
    for key: Vector3i in squares:
        if squares[key].size() < 2:
            continue
        for i in squares[key]:
            _wood_of[i] = _woods.size()
        _woods.append({"model": key.y, "batches": squares[key], "draws": {}, "copies": {}})

func _grown(mesh: Mesh) -> bool:
    for k in mesh.get_surface_count():
        var mat := mesh.surface_get_material(k)
        if mat and mat.resource_name.begins_with("Sway"):
            return true
    return false

# One draw per level with all copies that are this far away.
func _renew(wood: Dictionary) -> void:
    var lists := {}
    for i in wood.batches:
        if _lent.has(i):
            if not lists.has(_lent[i]):
                lists[_lent[i]] = PackedFloat32Array()
            if not wood.copies.has(i):
                wood.copies[i] = _buffer(i)
            lists[_lent[i]].append_array(wood.copies[i])
    for level in wood.draws:
        wood.draws[level].visible = lists.has(level)
    for level: int in lists:
        if not wood.draws.has(level):
            var made := MultiMeshInstance3D.new()
            made.multimesh = MultiMesh.new()
            made.multimesh.transform_format = MultiMesh.TRANSFORM_3D
            made.multimesh.use_custom_data = not details.is_empty()
            made.multimesh.mesh = _models[wood.model][level]
            add_child(made)
            wood.draws[level] = made
        var copies: MultiMesh = wood.draws[level].multimesh
        var count: int = lists[level].size() / (16 if copies.use_custom_data else 12)
        if copies.instance_count != count:
            copies.instance_count = count
        copies.buffer = lists[level]

func _process(_delta: float) -> void:
    if not _pretended.is_empty():
        _shine()
    for i in range(_work.size() - 1, -1, -1):
        if WorkerThreadPool.is_task_completed(_work[i]):
            WorkerThreadPool.wait_for_task_completion(_work[i])
            _work.remove_at(i)
    if automatic and visible:
        var camera := get_viewport().get_camera_3d()
        if camera:
            var eye := to_local(camera.global_position)
            if not _last.is_finite() or eye.distance_to(_last) >= PACE or _setting() != _rules:
                select_local(eye)
