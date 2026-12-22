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
## Moving water. Switch it off for the plain colours of the library.
@export var water := true
## Your own material for all water, instead of the one of the scene.
@export var water_material: Material
@export var waters: Dictionary
## Seven numbers for each fall: foot, direction, half width and height.
@export var sprays: PackedFloat32Array
## Materials for grounds made of soils, by the name of the material.
@export var grounds: Dictionary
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
            if surfaces and not grounds.is_empty():
                mesh = _soil(mesh)
            if water and not waters.is_empty():
                mesh = _flow(mesh, mesh != item.mesh)
            meshes.append(mesh)
        _models.append(meshes)
    resources.free()
    _weave()
    if water and water_material == null and not waters.is_empty():
        _fill()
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
        if instances.mesh.has_meta("theo_water"):
            # Light passes through and waves leave the box of the mesh.
            draw.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
            draw.extra_cull_margin = 2.0
        draw.multimesh = instances
        add_child(draw)
        draws.append(draw)
        _centers.append(Vector3(batch[3], batch[4], batch[5]))
        active.append(-2)
    select_local(eye)

func _soil(mesh: Mesh) -> Mesh:
    var own := mesh
    for surface in mesh.get_surface_count():
        var mat := mesh.surface_get_material(surface)
        if mat and grounds.has(mat.resource_name):
            # Preserve the shared import for other scene instances.
            if own == mesh:
                own = mesh.duplicate() as Mesh
            var soil := grounds[mat.resource_name] as ShaderMaterial
            soil.set_shader_parameter("origin", global_position)
            own.surface_set_material(surface, soil)
    return own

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

## A copy of the mesh with the materials of the water.
func _flow(mesh: Mesh, own: bool) -> Mesh:
    for surface in mesh.get_surface_count():
        var mat := mesh.surface_get_material(surface)
        if mat == null or not waters.has(mat.resource_name):
            continue
        if not own:
            mesh = mesh.duplicate() as Mesh
            own = true
        mesh.set_meta("theo_water", true)
        mesh.surface_set_material(surface, water_material if water_material else waters[mat.resource_name])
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
