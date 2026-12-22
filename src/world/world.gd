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
## Fine structure of stone, wood and metal. It uses standard materials and
## noise in world metres. Switch it off for materials of your own.
@export var surfaces := true
@export var finishes: Dictionary
const SIDE := 1024
const CELLS := 7.0
var draws: Array[MultiMeshInstance3D] = []
var active := PackedInt32Array()
var _models: Array = []
var _centers := PackedVector3Array()
var _last := Vector3.INF
var _tiles: Dictionary = {}
var _work: Array[int] = []

func _ready() -> void:
    if full_detail and RenderingServer.get_current_rendering_method() == "gl_compatibility":
        for child in get_children():
            if child is Light3D and child.has_meta("theo_compat_energy"):
                child.light_energy = float(child.get_meta("theo_compat_energy"))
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
            var mesh := item.mesh
            if surfaces and not finishes.is_empty():
                for surface in mesh.get_surface_count():
                    _finish(mesh.surface_get_material(surface) as BaseMaterial3D)
            if river_preview:
                for surface in mesh.get_surface_count():
                    var mat := mesh.surface_get_material(surface)
                    if mat and mat.resource_name == "ThWater":
                        # Preserve the shared import for other scene instances.
                        if mesh == item.mesh:
                            mesh = mesh.duplicate() as Mesh
                        mesh.surface_set_material(surface, river_preview)
            meshes.append(mesh)
        _models.append(meshes)
    resources.free()
    _weave()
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
        if full_detail:
            draw.lod_bias = 128.0
        draw.multimesh = instances
        add_child(draw)
        draws.append(draw)
        _centers.append(Vector3(batch[3], batch[4], batch[5]))
        active.append(-2)
    select_local(eye)

## [cells per metre, relief, contrast, seed, stretch along the height]
func _finish(mat: BaseMaterial3D) -> void:
    if mat == null or mat.has_meta("theo_surface") or not finishes.has(mat.resource_name):
        return
    mat.set_meta("theo_surface", true)
    # A baked or painted material already has its structure.
    if mat.albedo_texture or mat.normal_texture:
        return
    var f: Array = finishes[mat.resource_name]
    # Steps of the contrast let many materials share a few textures.
    var dark := 1.0 - snappedf(minf(0.8 * float(f[2]), 0.8), 0.08)
    mat.albedo_texture = _tile(int(f[3]), dark)
    # Keep the average brightness of the plain colour.
    var middle := Color(0.5 + 0.5 * dark, 0.0, 0.0).srgb_to_linear().r
    var base := mat.albedo_color.srgb_to_linear() / middle
    base.a = mat.albedo_color.a
    mat.albedo_color = base.linear_to_srgb()
    mat.normal_enabled = true
    mat.normal_texture = _tile(int(f[3]), -1.0)
    mat.normal_scale = clampf(6.0 * float(f[1]), 0.0, 2.0)
    mat.uv1_triplanar = true
    mat.uv1_world_triplanar = true
    mat.uv1_triplanar_sharpness = 4.0
    var size := 0.5 * float(f[0]) / CELLS
    mat.uv1_scale = Vector3(size, size / float(f[4]), size)

## Shades from `dark` to white, or a normal map below zero. One even pixel of
## the average stands in until the pattern is ready.
func _tile(number: int, dark: float) -> ImageTexture:
    var key := [number, dark]
    if not _tiles.has(key):
        var middle := 0.5 + 0.5 * dark
        var pixel := Image.create(1, 1, false, Image.FORMAT_RGB8)
        pixel.fill(Color(0.5, 0.5, 1.0) if dark < 0.0 else Color(middle, middle, middle))
        _tiles[key] = ImageTexture.create_from_image(pixel)
    return _tiles[key]

## The patterns take seconds, so they are drawn beside the running game.
func _weave() -> void:
    var seeds := {}
    for key in _tiles:
        if not seeds.has(key[0]):
            seeds[key[0]] = []
        seeds[key[0]].append([key[1], _tiles[key]])
    for number in seeds:
        _work.append(WorkerThreadPool.add_task(_pattern.bind(number, seeds[number])))

## True as soon as all surfaces show their final pattern.
func settled() -> bool:
    return _work.is_empty()

static func _pattern(number: int, tiles: Array) -> void:
    var noise := FastNoiseLite.new()
    noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
    noise.seed = number
    noise.frequency = CELLS / SIDE
    noise.fractal_octaves = 7
    noise.fractal_gain = 0.74
    noise.domain_warp_enabled = true
    noise.domain_warp_amplitude = 0.4 * SIDE / CELLS
    noise.domain_warp_frequency = CELLS / SIDE
    var ground := noise.get_seamless_image(SIDE, SIDE)
    for tile in tiles:
        var image := ground.duplicate() as Image
        var dark: float = tile[0]
        if dark < 0.0:
            image.bump_map_to_normal_map(10.0)
        else:
            # A line through 0.12 -> dark and 0.88 -> white.
            var slope := (1.0 - dark) / 0.76
            var contrast := 1.0 - 2.0 * (dark - 0.12 * slope)
            image.adjust_bcs(slope / contrast, contrast, 1.0)
            image.convert(Image.FORMAT_RGB8)
        image.generate_mipmaps()
        (tile[1] as ImageTexture).set_image.call_deferred(image)

func _exit_tree() -> void:
    for task in _work:
        WorkerThreadPool.wait_for_task_completion(task)
    _work.clear()

func select_local(camera: Vector3) -> void:
    if camera == _last or draws.size() != batches.size():
        return
    _last = camera
    for i in batches.size():
        var batch: Array = batches[i]
        var model := int(batch[0])
        var distance := maxf(camera.distance_to(_centers[i]) - float(batch[6]), 0.0)
        var level := -1
        if full_detail:
            level = 0
        elif distance < cutoff:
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
    for i in range(_work.size() - 1, -1, -1):
        if WorkerThreadPool.is_task_completed(_work[i]):
            WorkerThreadPool.wait_for_task_completion(_work[i])
            _work.remove_at(i)
    if automatic:
        var camera := get_viewport().get_camera_3d()
        if camera:
            select_local(to_local(camera.global_position))
