extends CharacterBody3D
## Walks a route from the node `Marks` of an exported area: around if it is
## closed, else there and back, with a rest at its waiting points. Add a
## CollisionShape3D whose foot is the origin of this body, then set `route`.

@export var route: Path3D
@export var speed := 1.6
signal arrived(seconds: float)

var offset := 0.0
var _way := 1.0
var _rest := 0.0
# Metres along the curve and seconds of each stop.
var _stops: Array[Vector2] = []

func _ready() -> void:
    if route:
        follow(route)

## Begin at the first point of a route.
func follow(path: Path3D) -> void:
    route = path
    offset = 0.0
    _way = 1.0
    _stops.clear()
    for wait: Array in route.get_meta("waits", []):
        # The curve up to a point is as long as the way to it.
        var part := Curve3D.new()
        for i in int(wait[0]) + 1:
            part.add_point(route.curve.get_point_position(i),
                route.curve.get_point_in(i), route.curve.get_point_out(i))
        _stops.append(Vector2(part.get_baked_length(), wait[1]))
    global_position = _place(0.0)
    reset_physics_interpolation()

func _place(at: float) -> Vector3:
    return route.global_transform * route.curve.sample_baked(at)

func _physics_process(delta: float) -> void:
    if not route:
        return
    var ahead := _place(offset) - global_position
    ahead.y = 0.0
    if _rest > 0.0:
        _rest -= delta
        ahead = Vector3.ZERO
    elif ahead.length() < 0.3:
        _advance(speed * delta)
    var pace := ahead.normalized() * minf(speed, ahead.length() * 8.0)
    velocity = Vector3(pace.x, velocity.y - 9.8 * delta if not is_on_floor() else 0.0, pace.z)
    move_and_slide()
    if pace.length() > 0.2:
        # The front of the exported models is +Z.
        rotation.y = lerp_angle(rotation.y, atan2(pace.x, pace.z), minf(1.0, 8.0 * delta))

func _advance(step: float) -> void:
    var long := route.curve.get_baked_length()
    var next := offset + _way * step
    for stop in _stops:
        if (stop.x - offset) * _way > 0.0 and (stop.x - next) * _way <= 0.0:
            next = stop.x
            _rest = stop.y
            arrived.emit(stop.y)
    if route.get_meta("closed", false):
        offset = fposmod(next, long)
    else:
        offset = clampf(next, 0.0, long)
        if offset == 0.0 or offset == long:
            _way = -signf(offset - 0.5 * long)
