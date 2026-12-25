extends Node3D
## Lamps of this area. Only the nearest are lit, the others keep their
## glowing material. Set `enabled` to false to use lights of your own.

@export var enabled := true
## Brightness of all lamps, 1 matches the picture of the native renderer.
@export var energy := 1.0
## Lamps lit at once. 0 picks 64 in Forward+ and 8 in Mobile and
## Compatibility, which light each mesh with no more than that.
@export_range(0, 512) var limit := 0
## Of these the nearest cast shadows. -1 picks 4, or none in Compatibility,
## where every lamp with a shadow is added on top and turns out too bright.
@export_range(-1, 64) var shadows := -1
## Metres from the camera to the reach of a lamp. It fades out on the way.
@export var distance := 60.0
@export var flicker := true
## Lamps of placed models: position, colour, energy, range, flicker.
@export var glows: PackedFloat32Array
## Models that carry such a lamp. Their own body must not hide the light.
@export var bearers: PackedInt32Array
## They are drawn on this layer alone, which `glows` ignore for shadows.
## The sun still sees them. Keep it in the cull mask of your camera.
@export_range(1, 20) var layer := 20
const STRIDE := 9
var _fixed: Array[Light3D] = []
var _at := PackedVector3Array()
var _range := PackedFloat32Array()
var _energy := PackedFloat32Array()
var _flicker := PackedFloat32Array()
var _off := PackedByteArray()
## Counts the calls of `switch`.
var changes := 0
# Lamp number -> its light, and the shares of its energy and shadow, now and
# as the place of the camera asks for.
var _lit: Dictionary = {}
var _share: Dictionary = {}
var _goal: Dictionary = {}
var _wanted: Dictionary = {}
var _waiting := false
var _again := false
var _fresh := true
var _free: Array[OmniLight3D] = []
var _eye := Vector3.INF
# Lamps that can matter within the next steps of the camera, and where they
# were gathered. A town has thousands.
const STEP := 12.0
var _near := PackedInt32Array()
var _from := Vector3.INF
var _ahead := Vector3.ZERO
var _set: Array = []
var _time := 0.0
# Godot 4.4 or later.
var _masks := ClassDB.class_has_method("Light3D", "set_shadow_caster_mask")

var _made := false

func _ready() -> void:
    var world := get_parent()
    if not world.is_node_ready():
        await world.ready
    if not _made:
        prepare(world)

## Read all lamps. A thread can do this once the world is prepared.
func prepare(world: Node) -> void:
    _made = true
    for child in get_children():
        if child is Light3D:
            _fixed.append(child)
            child.visible = false
            _add(child.position, child.light_energy,
                child.spot_range if child is SpotLight3D else child.omni_range,
                float(child.get_meta("flicker", 0.0)))
    for i in range(0, glows.size(), STRIDE):
        _add(Vector3(glows[i], glows[i+1], glows[i+2]), glows[i+6], glows[i+7], glows[i+8])
    _open(world)

func _add(at: Vector3, power: float, reach: float, calm: float) -> void:
    _at.append(at)
    _energy.append(power)
    _range.append(reach)
    _flicker.append(calm)
    _off.append(0)
    _from = Vector3.INF

## Switch the lamp nearest to a position of this area, for example a candle.
func switch(at: Vector3, on: bool) -> void:
    var best := -1
    for i in _at.size():
        if best < 0 or at.distance_squared_to(_at[i]) < at.distance_squared_to(_at[best]):
            best = i
    if best >= 0:
        _off[best] = 0 if on else 1
        changes += 1
        _again = true

## Places of the lamps that are switched off.
func dark() -> PackedVector3Array:
    var list := PackedVector3Array()
    for i in _at.size():
        if _off[i]:
            list.append(_at[i])
    return list

# A flame or a glass around the light would otherwise swallow it.
func _open(world: Node) -> void:
    var batches: Array = world.get("batches")
    var draws: Array = world.get("draws")
    for i in draws.size():
        if int(batches[i][0]) not in bearers:
            continue
        if _masks:
            draws[i].layers = 1 << (layer - 1)
        else:
            draws[i].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

func _budget() -> int:
    if limit > 0:
        return limit
    match RenderingServer.get_current_rendering_method():
        "forward_plus": return 64
        "gl_compatibility":
            return int(ProjectSettings.get_setting("rendering/limits/opengl/max_lights_per_object", 8))
    return 8

func _process(delta: float) -> void:
    _time += delta
    var camera := get_viewport().get_camera_3d()
    var eye: Vector3 = to_local(camera.global_position) if camera else get_parent().eye
    var ahead := global_basis.inverse() * -camera.global_basis.z if camera else Vector3.ZERO
    var now := [enabled, energy, limit, shadows, distance]
    var changed := now != _set
    if eye.distance_squared_to(_eye) > 0.0025 or ahead.dot(_ahead) < 0.9995 or changed or _again:
        # No fading after a change of the settings or a jump of the camera.
        _fresh = _fresh or changed or eye.distance_squared_to(_eye) > 25.0
        _eye = eye
        _ahead = ahead
        _again = false
        _set = now
        if changed or eye.distance_squared_to(_from) > STEP * STEP:
            _gather(eye)
        _choose(eye, ahead)
    for i in _lit.keys():
        var share: Vector2 = _share[i]
        var goal: Vector2 = _goal[i]
        var alive := flicker and _flicker[i] > 0.0
        if share == goal and not alive and not changed:
            continue
        # A quarter of a second hides every change of place in the line.
        share = goal if _fresh else share.move_toward(goal, 4.0 * delta)
        _share[i] = share
        var light: Light3D = _lit[i]
        light.light_energy = _energy[i] * energy * share.x * (_flame(i) if alive else 1.0)
        # Godot draws the shadow anew even when the same value is set.
        if light.shadow_enabled != (share.y > 0.0):
            light.shadow_enabled = share.y > 0.0
        light.shadow_opacity = share.y
        if share.x <= 0.0 and not _wanted.has(i):
            _drop(i)
            # The next in line may take the place.
            _again = _again or _waiting
    _fresh = false

# Three slow waves per lamp around 1, the same after every start.
func _flame(i: int) -> float:
    var t := _time + 7.31 * i
    return 1.0 + _flicker[i] * (0.5 * sin(2.3 * t) + 0.3 * sin(5.9 * t + i) + 0.2 * sin(13.7 * t + 2.0 * i))

func _gather(eye: Vector3) -> void:
    _from = eye
    _near.clear()
    for i in _at.size():
        if eye.distance_to(_at[i]) - _range[i] < distance + STEP:
            _near.append(i)

func _choose(eye: Vector3, ahead: Vector3) -> void:
    # Nearness counts in relation to the range, so a chandelier across the
    # room comes before a candle. Lamps that only light what lies behind the
    # camera step back.
    var order := PackedVector2Array()
    if enabled:
        for i in _near:
            var way := _at[i] - eye
            var d := way.length()
            var reach := _range[i]
            if d - reach < distance and not _off[i]:
                var behind := clampf(-way.dot(ahead) / reach - 1.0, 0.0, 2.0)
                order.append(Vector2(d / reach * (1.0 + behind), i))
        order.sort()
    var count := mini(_budget(), order.size())
    _wanted.clear()
    for rank in count:
        _wanted[int(order[rank].y)] = true
    for i in _lit.keys():
        if not _wanted.has(i):
            _goal[i] = Vector2.ZERO
            if _fresh:
                _drop(i)
    _waiting = false
    var casting := shadows
    if casting < 0:
        casting = 0 if RenderingServer.get_current_rendering_method() == "gl_compatibility" else 4
    # The next lamp in line is still dark and the last quarter fades, so
    # that nothing jumps while the camera moves.
    var fade := _ends(order, count)
    var shade := _ends(order, casting)
    for rank in count:
        var i := int(order[rank].y)
        var near := order[rank].x
        var light: Light3D = _lit.get(i)
        if light == null:
            # Lamps on their way out keep their place until they are dark.
            if _lit.size() >= count:
                _waiting = true
                continue
            light = _fixed[i] if i < _fixed.size() else _lamp(i)
            light.visible = true
            _lit[i] = light
            _share[i] = Vector2.ZERO
        var rest := distance + _range[i] - eye.distance_to(_at[i])
        _goal[i] = Vector2(
            _fade(near, fade) * clampf(rest / (0.2 * distance), 0.0, 1.0),
            _fade(near, shade) if rank < casting else 0.0)

func _drop(i: int) -> void:
    _lit[i].visible = false
    if i >= _fixed.size():
        _free.append(_lit[i])
    _lit.erase(i)

# Nearness where the fading starts and ends. It ends beyond the last lamp
# if all of them fit.
func _ends(order: PackedVector2Array, count: int) -> Vector2:
    if count >= order.size():
        return Vector2(INF, INF)
    return Vector2(order[maxi(count * 3 / 4 - 1, 0)].x, order[count].x)

func _fade(near: float, ends: Vector2) -> float:
    if ends.y == INF:
        return 1.0
    return clampf((ends.y - near) / maxf(ends.y - ends.x, 0.1 * ends.y + 0.0001), 0.0, 1.0)

func _lamp(i: int) -> OmniLight3D:
    var light: OmniLight3D = _free.pop_back()
    if light == null:
        light = OmniLight3D.new()
        light.omni_attenuation = 2.0
        light.light_specular = 0.5
        if _masks:
            light.set("shadow_caster_mask", 0xFFFFFFFF & ~(1 << (layer - 1)))
        add_child(light)
    var k := STRIDE * (i - _fixed.size())
    light.position = _at[i]
    light.light_color = Color(glows[k+3], glows[k+4], glows[k+5])
    light.omni_range = _range[i]
    return light
