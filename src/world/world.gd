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
var draws: Array[MultiMeshInstance3D] = []
var active := PackedInt32Array()
var _models: Array = []
var _centers := PackedVector3Array()
var _last := Vector3.INF

func _ready() -> void:
    var resources := library.instantiate()
    for i in levels.size():
        var meshes: Array[Mesh] = []
        for j in levels[i].size():
            var key := "P%03dL%d" % [i, j]
            var item := resources.find_child(key, true, false) as MeshInstance3D
            if item == null or item.mesh == null:
                resources.free()
                push_error("Missing mesh " + key)
                return
            meshes.append(item.mesh)
        _models.append(meshes)
    resources.free()
    for batch in batches:
        var draw := MultiMeshInstance3D.new()
        draw.name = "Batch%d" % draws.size()
        var instances := MultiMesh.new()
        instances.transform_format = MultiMesh.TRANSFORM_3D
        instances.mesh = _models[int(batch[0])][0]
        instances.instance_count = int(batch[2])
        for i in instances.instance_count:
            var k := 5 * (int(batch[1]) + i)
            var p := Vector3(placements[k], placements[k+1], placements[k+2])
            var basis := Basis(Vector3.UP, deg_to_rad(placements[k+3]))
            basis = basis.scaled(Vector3.ONE * placements[k+4])
            instances.set_instance_transform(i, Transform3D(basis, p))
        draw.multimesh = instances
        add_child(draw)
        draws.append(draw)
        _centers.append(Vector3(batch[3], batch[4], batch[5]))
        active.append(-2)
    select_local(eye)

func select_local(camera: Vector3) -> void:
    if camera == _last or draws.size() != batches.size():
        return
    _last = camera
    for i in batches.size():
        var batch: Array = batches[i]
        var model := int(batch[0])
        var distance := maxf(camera.distance_to(_centers[i]) - float(batch[6]), 0.0)
        var level := -1
        if distance < cutoff:
            level = 0
            var limits: Array = levels[model]
            while level + 1 < limits.size() and distance >= float(limits[level + 1]):
                level += 1
        if active[i] == level:
            continue
        if level >= 0:
            draws[i].multimesh.mesh = _models[model][level]
        draws[i].visible = level >= 0
        active[i] = level

func _process(_delta: float) -> void:
    if automatic:
        var camera := get_viewport().get_camera_3d()
        if camera:
            select_local(to_local(camera.global_position))
