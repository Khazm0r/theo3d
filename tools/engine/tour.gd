extends "res://walk.gd"
# The whole check of an area in the engine: walk to every room, along every
# path and down to each water with a real body, take pictures, then move the
# camera along the same way and measure every frame. The scripts of the area
# run as in a game.
# Arguments after "--": the route from `theo script --route`, output folder.

const EYE := 1.6
const TILE := Vector2i(384, 216)
const COLUMNS := 4
const FRAMES := 1500
const PATIENCE := 60000

var area: Node3D
var out := ""
var camera := Camera3D.new()
var label := Label.new()
var layer := CanvasLayer.new()
var shots := []
var tiles: Array[Image] = []
var issues := []
# Rooms of ruins that Theo knows to be out of reach.
var closed := []
var trail: Array[Vector3] = []
var lamps: Array[Vector3] = []
# Where a new piece of the way begins, without a jump to the one before.
var cuts := []

func _initialize() -> void:
    var args := OS.get_cmdline_user_args()
    var route = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
    out = args[1]
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene or not route is Dictionary:
        quit(3)
        return
    DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
    Engine.max_fps = 0
    area = scene.instantiate()
    root.add_child(area)
    camera.near = 0.05
    camera.far = 4000.0
    camera.fov = 75.0
    root.add_child(camera)
    camera.make_current()
    daylight()
    layer.visible = false
    label.position = Vector2(12, 8)
    label.add_theme_font_size_override("font_size", 40)
    label.add_theme_color_override("font_outline_color", Color.BLACK)
    label.add_theme_constant_override("outline_size", 12)
    layer.add_child(label)
    root.add_child(layer)
    for p in route.lamps:
        lamps.append(vector(p))
    tour.call_deferred(route)

# Sun and sky as a game would add them. Rooms still need their own light.
func daylight() -> void:
    if area.find_children("*", "WorldEnvironment", true, false) or area.find_children("*", "DirectionalLight3D", true, false):
        return
    var sun := DirectionalLight3D.new()
    sun.rotation = Vector3(-0.9, 0.6, 0.0)
    sun.shadow_enabled = true
    root.add_child(sun)
    var world := WorldEnvironment.new()
    world.environment = Environment.new()
    world.environment.sky = Sky.new()
    world.environment.sky.sky_material = ProceduralSkyMaterial.new()
    world.environment.background_mode = Environment.BG_SKY
    world.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
    world.environment.ambient_light_color = Color(0.75, 0.85, 1.0)
    world.environment.ambient_light_energy = 0.12
    root.add_child(world)

func vector(p: Array) -> Vector3:
    return Vector3(p[0], p[2], -p[1])

func place(p: Vector3) -> Array:
    return [snappedf(p.x, 0.01), snappedf(-p.z, 0.01), snappedf(p.y, 0.01)]

func issue(why: String, at: Vector3, fix: String, from: Dictionary) -> void:
    var entry := {"why": why, "at": place(at), "fix": fix}
    if from.has("line"):
        entry["line"] = int(from.line)
    if from.has("name"):
        entry["room"] = from.name
    issues.append(entry)

func tour(route: Dictionary) -> void:
    for i in 3:
        await physics_frame
    if area.get_script() == null:
        issue("script", Vector3.ZERO, "world.gd of the area does not run, see the errors", {})
    var begin := Time.get_ticks_msec()
    while area.has_method("settled") and not area.settled():
        await process_frame
        if Time.get_ticks_msec() - begin > PATIENCE:
            issue("unsettled", Vector3.ZERO, "the area never finishes its surfaces, settled() stays false", {})
            break
    if area.has_node("Tiles"):
        follow(area.get_node("Tiles"))
    space = root.world_3d.direct_space_state
    capsule.radius = radius + 0.01
    capsule.height = HEIGHT
    find_doors()
    meshes()
    body = CharacterBody3D.new()
    var hull := CollisionShape3D.new()
    var shape := CapsuleShape3D.new()
    shape.radius = radius
    shape.height = HEIGHT
    hull.shape = shape
    hull.position.y = HEIGHT * 0.5
    body.add_child(hull)
    root.add_child(body)
    var middle = null
    if route.legs:
        var leg: Dictionary = route.legs[0]
        middle = vector(leg.start if leg.has("start") else leg.ways[0][0]) + Vector3.UP
    await picture("view", vector(route.view), middle, {})
    var reached := 0
    var goals := 0
    for leg in route.legs:
        if leg.kind == "rooms":
            goals += leg.goals.size()
            reached += await rooms(leg)
        else:
            goals += 1
            if await outside(leg):
                reached += 1
    body.queue_free()
    body = null
    var speed := await measure(vector(route.view))
    await worst(speed)
    sheet()
    print("THEO_TOUR ", JSON.stringify({"goals": goals, "reached": reached, "closed": closed, "doors": opened,
        "metres": snappedf(metres, 0.1), "frames": speed, "shots": shots, "issues": issues,
        "adapter": RenderingServer.get_video_adapter_name(), "audio": AudioServer.get_driver_name()}))
    quit(0)

# Everything that should be drawn has something to draw.
func meshes() -> void:
    for node in area.find_children("*", "GeometryInstance3D", true, false):
        var mesh = null
        if node is MeshInstance3D:
            mesh = node.mesh
        elif node is MultiMeshInstance3D:
            mesh = node.multimesh.mesh if node.multimesh else null
        else:
            continue
        if mesh == null or mesh.get_surface_count() == 0:
            issue("mesh", node.global_position, "%s has nothing to draw, export the area again" % node.name, {})

func rooms(leg: Dictionary) -> int:
    var start := vector(leg.start)
    await around(start, wide())
    await open_at(start)
    var begin = ground(start + Vector3.UP * 0.5, 2.0)
    if begin == null or not fits(begin):
        issue("start", start, "nobody can stand at the start, move the things away", leg)
        return 0
    origin = begin
    blocked = {}
    await search(begin, Vector2i.ZERO)
    body.position = begin + Vector3.UP * 0.05
    body.velocity = Vector3.ZERO
    await physics_frame
    cuts.append(trail.size())
    trail.append(begin)
    var at := 0
    var reached := 0
    for g in leg.goals:
        var goal := box(g)
        var stuck = null
        var done := false
        for attempt in 25:
            var best := nearest(goal)
            if best < 0:
                break
            var way := path(at, best)
            stuck = await walk(way)
            if stuck == null:
                for i in way:
                    trail.append(nodes[i])
                at = best
                done = true
                break
            blocked[key(spots[missed].x, nodes[missed].y, spots[missed].y)] = true
            # Around it, from the last free place before.
            var last := parent[missed] if parent[missed] >= 0 else missed
            for i in nodes.size():
                if i != missed and nodes[i].distance_squared_to(body.position) < nodes[last].distance_squared_to(body.position):
                    last = i
            await around(nodes[last], wide())
            await search(nodes[last], spots[last])
            at = 0
        if done:
            reached += 1
            await inside(g, nodes[at])
        elif stuck != null:
            issue("stuck", stuck, "a body gets stuck here on the way to %s, move or widen what is there" % g.name, g)
            await picture("stuck " + g.name, stuck + Vector3.UP * EYE, null, g)
        else:
            issue("unreachable", goal[1], "no way leads here, see the hints of theo script --check", g)
            await picture("no way to " + g.name, vector(g.stand) + Vector3.UP * EYE, null, g)
    for c in leg.get("closed", []):
        closed.append("%s/%s" % [leg.name, c.name])
        # The last step of a broken stair, or a narrow ledge, is no room.
        var left := nodes.filter(func(p): return within(box(c), p, -0.15, 0.5))
        if left.size() * cell * cell >= 1.5:
            issue("open", vector(c.at), "theo script --check calls this room closed, but a way leads here", c)
    return reached

# Name, middle of the floor, half the size and turn, as `nearest` wants it.
func box(g: Dictionary) -> Array:
    return [g.name, vector(g.at), Vector3(g.size[0], 0, g.size[1]) * 0.5, deg_to_rad(g.yaw)]

func within(goal: Array, p: Vector3, low: float, high: float) -> bool:
    var local: Vector3 = (p - goal[1]).rotated(Vector3.UP, -goal[3])
    return absf(local.x) <= goal[2].x and absf(local.z) <= goal[2].z and local.y >= low and local.y <= high

# Along a line on the ground. A tree in the middle can be passed at the side.
func outside(leg: Dictionary) -> bool:
    var stuck = null
    var done := 0
    for way in leg.ways:
        var points: Array[Vector3] = []
        for p in way:
            points.append(vector(p))
        await around(points[0], 30.0)
        var ok := false
        for side in [0.0, 0.25, -0.25]:
            var line: Array[Vector3] = []
            for i in points.size():
                var ahead := points[mini(i + 1, points.size() - 1)] - points[maxi(i - 1, 0)]
                var across: Vector3 = Vector3(-ahead.z, 0, ahead.x).normalized() * side * float(leg.width)
                var q = ground(points[i] + across + Vector3.UP, 3.0)
                if q != null:
                    line.append(q)
            if line.size() < 2:
                continue
            # No search here, these are only places to go.
            nodes = line
            body.position = line[0] + Vector3.UP * 0.1
            body.velocity = Vector3.ZERO
            await physics_frame
            var all: Array[int] = []
            all.assign(range(line.size()))
            var end = await walk(all)
            if end == null:
                cuts.append(trail.size())
                trail.append_array(line)
                ok = true
                break
            if stuck == null:
                stuck = end
        if ok:
            done += 1
            if done == 1:
                # Down to the water, or on along the path.
                var from := 0 if leg.kind == "shore" else nodes.size() / 3
                await picture(leg.name, nodes[from] + Vector3.UP * EYE, nodes[-1] + Vector3.UP * 0.8, leg)
        if done == 3:
            break
    if done > 0:
        return true
    var at: Vector3 = stuck if stuck != null else vector(leg.ways[0][0])
    issue("stuck", at, "a body cannot walk here, make the ground flatter or clear the way", leg)
    await picture("stuck " + leg.name, at + Vector3.UP * EYE, null, leg)
    return false

func open_to(from: Vector3, dir: Vector3) -> float:
    var ray := PhysicsRayQueryParameters3D.create(from, from + dir * 40.0)
    if body:
        ray.exclude = [body.get_rid()]
    var hit := space.intersect_ray(ray)
    return from.distance_to(hit.position) if hit else 40.0

# The place in a room with the longest view, and its lamps.
func inside(room: Dictionary, at: Vector3) -> void:
    var goal := box(room)
    var best := at
    var view := Vector3.FORWARD
    var far := 0.0
    var list: Array[Vector3] = [at]
    for i in range(0, nodes.size(), maxi(1, nodes.size() / 4000)):
        if within(goal, nodes[i], -0.5, 0.5):
            list.append(nodes[i])
    for i in range(0, list.size(), maxi(1, list.size() / 40)):
        var eye := list[i] + Vector3.UP * EYE
        # Through the middle of the room, not into the next one.
        var middle: Vector3 = goal[1] + Vector3.UP * EYE - eye
        if middle.length() < 0.5:
            continue
        var d := minf(open_to(eye, middle.normalized()), middle.length() * 2.0)
        if d > far:
            far = d
            best = list[i]
            view = middle.normalized()
    var eye := best + Vector3.UP * EYE
    await picture(room.name, eye, eye + view, room)
    var high := float(room.size[2])
    var near := 0
    for p in lamps:
        if within(goal, area.to_global(p), -0.1, high):
            near += 1
    if near == 0:
        return
    for light in area.find_children("*", "Light3D", true, false):
        if not light is DirectionalLight3D and light.is_visible_in_tree() and light.light_energy > 0.0:
            if within(goal, light.global_position, -0.1, high):
                return
    issue("lamps", goal[1], "%d lamps here but none is lit, look at the node Lights" % near, room)

# Look at a target, or in the direction with the longest view.
func picture(title: String, eye: Vector3, target, from: Dictionary) -> void:
    if target == null:
        var far := -1.0
        for i in 16:
            var dir := Vector3(sin(TAU * i / 16.0), -0.05, cos(TAU * i / 16.0))
            var d := open_to(eye, dir)
            if d > far:
                far = d
                target = eye + dir
    await around(eye, INF)
    camera.global_position = eye
    if eye.distance_to(target) < 0.1:
        target = eye + Vector3.FORWARD
    camera.look_at(target)
    # Fading lamps, shadows and exposure settle.
    for i in 30:
        await process_frame
    var number := shots.size() + 1
    label.text = "%d  %s" % [number, title]
    var image := await grab()
    layer.visible = true
    var tile := await grab()
    layer.visible = false
    tile.convert(Image.FORMAT_RGB8)
    tile.resize(TILE.x, TILE.y, Image.INTERPOLATE_BILINEAR)
    tiles.append(tile)
    var file := "%02d_%s.jpg" % [number, title.replace(" ", "_").validate_filename()]
    image.save_jpg(out.path_join(file), 0.85)
    shots.append({"n": number, "name": title, "at": place(eye), "file": file})
    image.resize(16, 9, Image.INTERPOLATE_TRILINEAR)
    var light := 0.0
    for x in 16:
        for y in 9:
            light += image.get_pixel(x, y).get_luminance() / 144.0
    if light < 0.012:
        issue("black", eye, "the picture is black, add a lamp or a window", from)
    # The body moves by the time of a physics frame, not of a drawn one.
    await physics_frame

func grab() -> Image:
    await RenderingServer.frame_post_draw
    await RenderingServer.frame_post_draw
    return root.get_texture().get_image()

# Every frame of a camera that follows the way of the body.
func measure(view: Vector3) -> Dictionary:
    var eyes: Array[Vector3] = []
    var looks: Array[Vector3] = []
    cuts.append(trail.size())
    var long := 0.0
    for c in cuts.size() - 1:
        for i in range(cuts[c] + 1, cuts[c + 1]):
            long += trail[i].distance_to(trail[i - 1])
    if long < 2.0:
        # No way at all, so look around once.
        for i in 240:
            eyes.append(view)
            looks.append(Vector3(sin(TAU * i / 240.0), -0.05, cos(TAU * i / 240.0)))
    else:
        var step := maxf(0.05, long / FRAMES)
        var rest := 0.0
        for c in cuts.size() - 1:
            var dir := Vector3.ZERO
            for i in range(cuts[c] + 1, cuts[c + 1]):
                var a := trail[i - 1]
                var b := trail[i]
                var ahead := trail[mini(i + 6, cuts[c + 1] - 1)] - a
                ahead.y = 0.0
                if ahead.length() > 0.1:
                    # Turn like a person, half way back needs any side.
                    dir += ahead.normalized() * 0.3 + ahead.rotated(Vector3.UP, 0.1).normalized() * 0.01
                    dir = dir.normalized() if dir.length() > 0.01 else ahead.normalized()
                if dir == Vector3.ZERO:
                    dir = Vector3.FORWARD
                var part := a.distance_to(b)
                while rest < part:
                    eyes.append(a.lerp(b, rest / part) + Vector3.UP * EYE)
                    looks.append(dir)
                    rest += step
                rest -= part
    var rid := root.get_viewport_rid()
    RenderingServer.viewport_set_measure_render_time(rid, true)
    camera.global_position = eyes[0]
    camera.look_at(eyes[0] + looks[0])
    await around(eyes[0], INF)
    if stream:
        # From here on as in a game.
        stream.automatic = true
    for i in 20:
        await process_frame
    var late := 0
    var times := PackedFloat32Array()
    var gpu := 0.0
    var cpu := 0.0
    var most := 0
    var calls := 0
    var last := Time.get_ticks_usec()
    for i in eyes.size():
        camera.global_position = eyes[i]
        camera.look_at(eyes[i] + looks[i])
        await process_frame
        if stream and not stream.complete(20.0):
            # Much faster than anybody walks. The wait is no slow frame.
            late += 1
            await around(eyes[i], 20.0)
            last = Time.get_ticks_usec()
            await process_frame
        var now := Time.get_ticks_usec()
        times.append((now - last) / 1000.0)
        last = now
        gpu += RenderingServer.viewport_get_measured_render_time_gpu(rid)
        cpu += RenderingServer.viewport_get_measured_render_time_cpu(rid)
        most = maxi(most, root.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME))
        calls = maxi(calls, root.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME))
    var n := times.size()
    var order := range(n)
    order.sort_custom(func(a, b): return times[a] > times[b])
    var sum := 0.0
    for t in times:
        sum += t
    var count := maxi(1, n / 100)
    var low := 0.0
    for i in count:
        low += times[order[i]] / count
    var middle: float = times[order[n / 2]]
    var peaks := []
    for i in order:
        if times[i] < maxf(3.0 * middle, 20.0) or peaks.size() == 5:
            break
        if peaks.all(func(p): return absi(p - i) >= 15):
            peaks.append(i)
    # The slowest stretch of thirty frames, not a single hitch.
    var slow := 0
    var most_ms := 0.0
    for i in range(0, maxi(1, n - 29), 10):
        var part := times.slice(i, i + 30)
        part.sort()
        if part[part.size() / 2] > most_ms:
            most_ms = part[part.size() / 2]
            slow = mini(i + 15, n - 1)
    var hitches := []
    for p in peaks:
        hitches.append({"ms": snappedf(times[p], 0.1), "at": place(eyes[p]), "to": place(eyes[p] + looks[p])})
    return {"count": n, "average_ms": snappedf(sum / n, 0.01), "median_ms": snappedf(middle, 0.01),
        "worst_1_percent_ms": snappedf(low, 0.01), "gpu_ms": snappedf(gpu / n, 0.01), "cpu_ms": snappedf(cpu / n, 0.01),
        "slowest": {"ms": snappedf(most_ms, 0.01), "at": place(eyes[slow]), "to": place(eyes[slow] + looks[slow])},
        "triangles": most, "draws": calls, "hitches": hitches, "waited": late}

func worst(speed: Dictionary) -> void:
    var list: Array = [["slowest", speed.slowest]]
    for h in speed.hitches:
        list.append(["hitch", h])
    for i in list.size():
        if i < 3:
            await picture(list[i][0], vector(list[i][1].at), vector(list[i][1].to), {})
        list[i][1].erase("to")

func sheet() -> void:
    var rows := ceili(float(tiles.size()) / COLUMNS)
    var all := Image.create_empty(TILE.x * COLUMNS, TILE.y * rows, false, Image.FORMAT_RGB8)
    for i in tiles.size():
        all.blit_rect(tiles[i], Rect2i(Vector2i.ZERO, TILE), Vector2i(i % COLUMNS, i / COLUMNS) * TILE)
    all.save_jpg(out.path_join("sheet.jpg"), 0.9)
