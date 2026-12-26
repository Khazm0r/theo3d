extends Node3D
## A door, gate, lid, lamp, fire, seat or bed of this area. Everything here
## works from a game as it is, and a game may put a script of its own in its
## place: the nodes below and the values above `open` stay the same.
##
## The parts that move are bodies below this node, so a ray that hits a leaf
## finds this script in its parent. All of them are in the group "theo_use".

## The leaf stands still, open or closed.
signal moved(open: bool)
## A lamp or fire was switched.
signal switched(on: bool)

## door, lid, lamp, fire, seat, bed or the name from the script.
@export var kind := ""
## One entry per moving part: its name, "turn" or "slide", then the axis or the
## way, the angle in radians and the seconds until it is open.
@export var moves: Array = []
## Parts that glow or burn, and whether each disappears with its light.
@export var burns: Array = []
## Lights of this thing, which `Lights` of the area draws.
@export var glows: PackedVector3Array
## Number of the building, which hides its things from far away.
@export var home := -1
## A closed thing with this on stays closed, an open one stays open.
@export var locked := false
@export var is_open := false
@export var lit := true
## 0 closed, 1 open.
var share := 0.0
var _rest: Array[Transform3D] = []
static var _dark := {}

func _ready() -> void:
    add_to_group("theo_use")
    if _rest.is_empty():
        _learn()
    share = 1.0 if is_open else 0.0
    _pose()
    set_physics_process(false)
    if not lit:
        lit = true
        switch.call_deferred(false)

func _learn() -> void:
    for move in moves:
        _rest.append((get_node(NodePath(move[0])) as Node3D).transform)

## What a player means with one key: open or close, light or put out.
func use() -> void:
    if not moves.is_empty():
        if is_open:
            close()
        else:
            open()
    elif not burns.is_empty():
        switch(not lit)

func open() -> void:
    _go(true)

func close() -> void:
    _go(false)

## At once, for example after loading a saved game.
func set_open(value: bool) -> void:
    is_open = value
    share = 1.0 if value else 0.0
    _pose()
    set_physics_process(false)

func _go(value: bool) -> void:
    if locked or moves.is_empty() or is_open == value:
        return
    is_open = value
    set_physics_process(true)

func _physics_process(delta: float) -> void:
    var goal := 1.0 if is_open else 0.0
    var seconds := 0.05
    for move in moves:
        seconds = maxf(seconds, float(move[4]))
    share = move_toward(share, goal, delta / seconds)
    _pose()
    if share == goal:
        set_physics_process(false)
        moved.emit(is_open)

func _pose() -> void:
    # It starts and stops softly.
    var part := smoothstep(0.0, 1.0, share)
    for i in moves.size():
        var move: Array = moves[i]
        var leaf := get_node(NodePath(move[0])) as Node3D
        if move[1] == "turn":
            leaf.transform = Transform3D(_rest[i].basis * Basis(move[2], float(move[3]) * part), _rest[i].origin)
        else:
            leaf.transform = _rest[i].translated(move[2] * part)

## Light a lamp or fire, or put it out.
func switch(on: bool) -> void:
    if burns.is_empty() or lit == on:
        return
    lit = on
    for burn in burns:
        var part := get_node(NodePath(burn[0])) as Node3D
        if burn[1]:
            part.visible = on
            continue
        for draw in part.get_children():
            if draw is MultiMeshInstance3D:
                if not draw.has_meta("theo_lit"):
                    draw.set_meta("theo_lit", draw.multimesh.mesh)
                draw.multimesh.mesh = draw.get_meta("theo_lit") if on else _unlit(draw.get_meta("theo_lit"))
    var area := get_parent()
    while area and not area.has_node("Lights"):
        area = area.get_parent()
    if area and area.get_node("Lights").has_method("switch"):
        var lights: Node3D = area.get_node("Lights")
        for at in glows:
            lights.switch(lights.to_local(to_global(at)), on)
    switched.emit(on)

# The same mesh with materials that do not glow. All copies share it.
static func _unlit(mesh: Mesh) -> Mesh:
    if _dark.has(mesh):
        return _dark[mesh]
    var made := mesh.duplicate() as Mesh
    for k in mesh.get_surface_count():
        var mat := mesh.surface_get_material(k)
        if mat is ShaderMaterial and mat.get_shader_parameter("emission") != null:
            mat = mat.duplicate()
            mat.set_shader_parameter("emission", Vector3.ZERO)
        elif mat is BaseMaterial3D and mat.emission_enabled:
            mat = mat.duplicate()
            mat.emission_enabled = false
        made.surface_set_material(k, mat)
    _dark[mesh] = made
    return made

## Free places to sit or lie: markers whose -Z is where the person looks, or
## the way from the head to the feet. Their names start with Sit or Lie.
func places() -> Array[Marker3D]:
    var list: Array[Marker3D] = []
    for child in get_children():
        if child is Marker3D:
            list.append(child)
    return list
