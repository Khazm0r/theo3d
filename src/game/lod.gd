extends Node3D
## Metres from the active camera to the transformed center of the model.
## All levels stay loaded. Use select_distance() with automatic off for manual control.

@export var center: Vector3
@export var distances: PackedFloat64Array
@export var automatic := true
var active := -1

func _ready() -> void:
    select_distance(0.0)

func select_distance(distance_m: float) -> int:
    var level := 0
    while level < distances.size() and distance_m >= distances[level]:
        level += 1
    if active != level:
        for i in range(distances.size() + 1):
            get_node("LOD%d" % i).visible = (i == level)
        active = level
    return level

func _process(_delta: float) -> void:
    if automatic and not distances.is_empty():
        var camera := get_viewport().get_camera_3d()
        if camera:
            select_distance(camera.global_position.distance_to(to_global(center)))
