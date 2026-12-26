extends Node3D
## Grass around the camera in chunks of one shared mesh per distance. Blades
## stand on the collision heights. Nothing grows on paths, in water, inside
## models or on steep rock, that is part of the density texture.

@export var enabled := true:
    set(value):
        enabled = value
        visible = value
## Grass gets shadows of other things. Casting its own costs much more.
@export var shadows := false:
    set(value):
        shadows = value
        for chunk in _chunks.values():
            chunk.cast_shadow = _casting()
@export_range(0.0, 2.0) var density := 1.0:
    set(value):
        density = value
        _tell("amount", density)
        _tell("simple", _from(SIMPLE))
        _last = Vector2i.MAX
@export_range(20.0, 150.0) var reach := 90.0:
    set(value):
        reach = value
        _tell("reach", reach)
        _last = Vector2i.MAX
## Direction and strength in the plane of X and Z.
@export var wind := Vector2(0.6, -0.25):
    set(value):
        wind = value
        _tell("wind", Vector2(wind.x, -wind.y))
## Up to four nodes that press the grass down, such as the player.
@export var benders: Array[NodePath] = []
@export var bend_radius := 0.7
@export var material: ShaderMaterial
## Height fields row by row from the smallest X and Y of the script.
@export var tiles: Array[HeightMapShape3D] = []
@export var columns := 1
@export var step := 1.0
## Corner of the ground and its size, X and -Z.
@export var area := Vector4(0, 0, 1, 1)
@export var span := Vector2(0, 1)
## Place of the area in a larger world, where the patterns go on.
@export var shift := Vector3.ZERO
const CHUNK := 8.0
## A chunk has this many bunches of 16 blades and a flower.
const BUNCHES := 640
## Share of the blades in the mesh of each distance.
const LEVELS := [1.0, 0.6, 0.35, 0.2, 0.11, 0.065]
## Levels from here on have single triangles as blades.
const SIMPLE := 2
var _meshes: Array[ArrayMesh] = []
var _chunks: Dictionary = {}
var _spare: Array[MeshInstance3D] = []
var _last := Vector2i.MAX
var _bent := false
var _made := false

func _ready() -> void:
    visible = enabled
    if not _made:
        prepare()
    _tell("amount", density)
    _tell("simple", _from(SIMPLE))
    _tell("reach", reach)
    _tell("wind", Vector2(wind.x, -wind.y))
    _tell("origin", global_position - shift)

## Build what needs no scene tree. A thread can do this beforehand.
func prepare() -> void:
    _made = true
    var near := _bunches(LEVELS[0], false)
    var far := _bunches(LEVELS[SIMPLE], true)
    for level in LEVELS.size():
        _meshes.append(_mesh(near if level < SIMPLE else far, LEVELS[level]))
    material.set_shader_parameter("heights", _heights())
    material.set_shader_parameter("soil", _soils())

## Mean colours of the main soil and its patches. The grass ends in them.
func _soils() -> PackedFloat32Array:
    var list := PackedFloat32Array()
    list.resize(8)
    var grounds: Variant = get_parent().get("grounds") if get_parent() else null
    if not grounds is Dictionary:
        return list
    for ground: Variant in grounds.values():
        if not ground is ShaderMaterial or not ground.get_shader_parameter("mapped"):
            continue
        var low: Variant = ground.get_shader_parameter("low")
        var high: Variant = ground.get_shader_parameter("high")
        if low and high and low.size() > 1 and high.size() > 1:
            list.clear()
            for i in 2:
                var middle: Vector3 = low[i].lerp(high[i], 0.5)
                list.append_array([middle.x, middle.y, middle.z, 1.0])
            break
    return list

## Share of the blades that the shader keeps at a distance.
func _share(away: float) -> float:
    return pow(minf(1.0, 9.0 / away), 1.3)

## Distance from which the blades of a level are enough.
func _from(level: int) -> float:
    return 0.0 if level == 0 else 9.0 * pow(maxf(density, 0.1) / LEVELS[level], 1.0 / 1.3) + 0.3

func _tell(key: String, value: Variant) -> void:
    if material:
        material.set_shader_parameter(key, value)

func _casting() -> GeometryInstance3D.ShadowCastingSetting:
    if shadows:
        return GeometryInstance3D.SHADOW_CASTING_SETTING_ON
    return GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

## All height fields as one texture. Rows of a shape run along +Z.
func _heights() -> ImageTexture:
    var side := tiles[0].map_width
    @warning_ignore("integer_division")
    var rows := tiles.size() / columns
    var cells := side - 1
    var width := columns * cells + 1
    var data := PackedFloat32Array()
    for y in rows:
        for line in range(0 if y == 0 else 1, side):
            for x in columns:
                var from := (side - 1 - line) * side + (0 if x == 0 else 1)
                var map := tiles[y * columns + x].map_data
                data.append_array(map.slice(from, (side - line) * side))
    for i in data.size():
        data[i] *= step
    var image := Image.create_from_data(width, rows * cells + 1, false, Image.FORMAT_RF, data.to_byte_array())
    material.set_shader_parameter("grid", Vector3(step, width, rows * cells + 1))
    return ImageTexture.create_from_image(image)

## Bunch by bunch, so a part from the start is a thinner meadow of the same
## blades and a change of the level is not seen.
func _bunches(share: float, plain: bool) -> Array:
    var points := PackedVector3Array()
    var side := PackedVector2Array()
    var form := PackedVector2Array()
    var colors := PackedColorArray()
    var index := PackedInt32Array()
    var dice := [RandomNumberGenerator.new(), RandomNumberGenerator.new()]
    dice[0].seed = 71
    dice[1].seed = 72
    var line := [[0.0, -1.0], [0.0, 1.0], [0.55, -0.72], [0.55, 0.72], [1.0, 0.0]]
    if plain:
        line = [[0.0, -1.0], [0.0, 1.0], [1.0, 0.0]]
    for i in 17 * int(BUNCHES * share):
        var flower := i % 17 == 16
        var random: RandomNumberGenerator = dice[int(flower)]
        @warning_ignore("integer_division")
        var bunch := i / 17
        var rank := float(bunch) if flower else bunch + (i % 17) / 16.0
        rank /= BUNCHES
        var root := Vector3(random.randf() * CHUNK, 0.0, random.randf() * CHUNK)
        var shape := Vector2(random.randf() * TAU, random.randf_range(0.5, 1.1))
        var color := Color(random.randf_range(0.1, 0.6), random.randf(), random.randf(), 0.0)
        var wide := random.randf_range(0.013, 0.021)
        var pick := random.randi() % 3
        if flower:
            shape.y = random.randf_range(1.0, 1.3)
            color.a = [0.3, 0.6, 0.95][pick]
        var first := points.size()
        for spot in line:
            points.append(root + Vector3(0, spot[0], 0))
            side.append(Vector2(spot[1] * wide, rank))
        index.append_array([first, first + 1, first + 2])
        if not plain:
            index.append_array([first + 1, first + 3, first + 2, first + 2, first + 3, first + 4])
        if flower:
            var head := points.size()
            for k in 6:
                points.append(root + Vector3(0, 2.0 + k / 6.0, 0))
                side.append(Vector2(1.0 if k % 2 == 0 else 0.6, rank))
            for k in 4:
                index.append_array([head, head + k + 1, head + k + 2])
        while colors.size() < points.size():
            colors.append(color)
            form.append(shape)
    var arrays := []
    arrays.resize(Mesh.ARRAY_MAX)
    arrays[Mesh.ARRAY_VERTEX] = points
    arrays[Mesh.ARRAY_TEX_UV] = side
    arrays[Mesh.ARRAY_TEX_UV2] = form
    arrays[Mesh.ARRAY_COLOR] = colors
    arrays[Mesh.ARRAY_INDEX] = index
    return arrays

func _mesh(from: Array, share: float) -> ArrayMesh:
    # Blades of 5 or 3 points with 3 or 1 triangles, and a head of 6 and 4.
    var near: bool = from[Mesh.ARRAY_INDEX][3] == 1
    var count := int(BUNCHES * share)
    var arrays := from.duplicate()
    for kind in [Mesh.ARRAY_VERTEX, Mesh.ARRAY_TEX_UV, Mesh.ARRAY_TEX_UV2, Mesh.ARRAY_COLOR]:
        arrays[kind] = from[kind].slice(0, count * (91 if near else 57))
    arrays[Mesh.ARRAY_INDEX] = from[Mesh.ARRAY_INDEX].slice(0, count * (165 if near else 63))
    var mesh := ArrayMesh.new()
    mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
    mesh.custom_aabb = AABB(Vector3(-1, span.x - 1.0, -1), Vector3(CHUNK + 2, span.y - span.x + 3.0, CHUNK + 2))
    mesh.surface_set_material(0, material)
    return mesh

## Place the chunks around a position. Runs by itself with a camera.
func grow(eye: Vector3) -> void:
    var here := Vector2i((Vector2(eye.x, eye.z) / (0.25 * CHUNK)).floor())
    if here == _last:
        return
    _last = here
    var needed := {}
    var starts := range(LEVELS.size()).map(_from)
    var most := int(ceil(reach / CHUNK)) + 1
    var middle := Vector2i((Vector2(eye.x, eye.z) / CHUNK).floor())
    for y in range(middle.y - most, middle.y + most + 1):
        for x in range(middle.x - most, middle.x + most + 1):
            var corner := Vector2(x, y) * CHUNK
            var near := Vector2(eye.x, eye.z).clamp(corner, corner + Vector2(CHUNK, CHUNK))
            var away := near.distance_to(Vector2(eye.x, eye.z)) - 0.36 * CHUNK
            var outside := corner.x + CHUNK < area.x or corner.x > area.x + area.z \
                or -corner.y < area.y or -corner.y - CHUNK > area.y + area.w
            if away > reach or outside:
                continue
            var level := 0
            while level + 1 < LEVELS.size() and away >= starts[level + 1]:
                level += 1
            needed[Vector2i(x, y)] = level
    for key in _chunks.keys():
        if not needed.has(key):
            _chunks[key].visible = false
            _spare.append(_chunks[key])
            _chunks.erase(key)
    for key in needed:
        var chunk: MeshInstance3D = _chunks.get(key)
        if chunk == null:
            chunk = _spare.pop_back() if not _spare.is_empty() else _chunk()
            chunk.position = Vector3(key.x * CHUNK, 0, key.y * CHUNK)
            chunk.visible = true
            _chunks[key] = chunk
        chunk.mesh = _meshes[needed[key]]

func _chunk() -> MeshInstance3D:
    var chunk := MeshInstance3D.new()
    chunk.cast_shadow = _casting()
    chunk.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
    add_child(chunk)
    return chunk

func _process(_delta: float) -> void:
    if not enabled:
        return
    var camera := get_viewport().get_camera_3d()
    if camera:
        grow(to_local(camera.global_position))
    if not benders.is_empty() or _bent:
        var list := PackedFloat32Array()
        for path in benders.slice(0, 4):
            var node := get_node_or_null(path) as Node3D
            if node:
                var p := node.global_position
                list.append_array([p.x, p.y, p.z, bend_radius])
        _bent = not list.is_empty()
        list.resize(16)
        material.set_shader_parameter("benders", list)
