extends SceneTree
# Measure the frames of an exported area from the eyes of a visitor: once
# around the building, in through its entrance and through every room.
# Without rooms the way crosses the area. The way is the same in each run.

const EYE := 1.7
var compare := false

func _initialize() -> void:
    var size := Vector2i(1920, 1080)
    var step := 0.2
    var picture := ""
    var switches := {}
    for arg in OS.get_cmdline_user_args():
        var pair := arg.split("=", true, 1)
        match pair[0]:
            "size": size = Vector2i(int(pair[1].get_slice("x", 0)), int(pair[1].get_slice("x", 1)))
            "step": step = float(pair[1])
            "picture": picture = pair[1]
            "compare": compare = true
            "set": switches[pair[1].get_slice(":", 0)] = float(pair[1].get_slice(":", 1))
    Engine.max_fps = 0
    var view := SubViewport.new()
    view.size = size
    view.own_world_3d = true
    view.use_occlusion_culling = true
    view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
    root.add_child(view)
    RenderingServer.viewport_set_measure_render_time(view.get_viewport_rid(), true)
    var sun := DirectionalLight3D.new()
    sun.rotation_degrees = Vector3(-42, 35, 0)
    sun.shadow_enabled = true
    view.add_child(sun)
    var world := WorldEnvironment.new()
    world.environment = Environment.new()
    world.environment.background_mode = Environment.BG_COLOR
    world.environment.background_color = Color(0.6, 0.75, 0.9)
    world.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
    world.environment.ambient_light_color = Color(0.7, 0.8, 1.0)
    world.environment.ambient_light_energy = 0.35
    view.add_child(world)
    var camera := Camera3D.new()
    camera.fov = 70
    camera.far = 1500
    view.add_child(camera)
    run.call_deferred(view, camera, step, picture, switches)

func run(view: SubViewport, camera: Camera3D, step: float, picture: String, switches: Dictionary) -> void:
    var begin := Time.get_ticks_usec()
    var packed := load("res://models/area/world.tscn") as PackedScene
    var read := Time.get_ticks_usec()
    var area := packed.instantiate()
    for key in switches:
        area.set(key, switches[key])
    view.add_child(area)
    var added := Time.get_ticks_usec()
    await process_frame
    await physics_frame
    var first := Time.get_ticks_usec()
    var way := route(area)
    camera.look_at_from_position(way[0], way[1])
    camera.current = true
    await around(area, INF)
    for i in 90:
        await process_frame
    if compare:
        await hidden(view, camera, area, way)
        return
    var times := PackedFloat32Array()
    var gpu := PackedFloat32Array()
    var cpu := 0.0
    var draws := 0.0
    var seen := 0.0
    var faces := 0.0
    var rid := view.get_viewport_rid()
    var last := Time.get_ticks_usec()
    var look := way[1] - way[0]
    var late := 0
    for i in way.size() - 1:
        var a := way[i]
        var b := way[i + 1]
        var count := maxi(1, int(a.distance_to(b) / step))
        for k in count:
            var p := a.lerp(b, float(k) / count)
            look = look.normalized().slerp((b - a).normalized(), 0.12) if look.normalized().dot((b - a).normalized()) > -0.99 else b - a
            camera.look_at_from_position(p, p + look)
            await process_frame
            if await around(area, 40.0):
                # The way is faster than a game. The wait is no slow frame.
                late += 1
                last = Time.get_ticks_usec()
                continue
            var now := Time.get_ticks_usec()
            times.append((now - last) / 1000.0)
            last = now
            gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
            cpu += RenderingServer.viewport_get_measured_render_time_cpu(rid)
            seen += RenderingServer.viewport_get_render_info(rid, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME)
            draws += info(rid, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME)
            faces += info(rid, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME)
    var n := times.size()
    var sum := 0.0
    for t in times:
        sum += t
    times.sort()
    gpu.sort()
    var worst := 0.0
    var tail := maxi(1, n / 100)
    for i in tail:
        worst += times[n - 1 - i]
    if picture:
        camera.look_at_from_position(way[way.size() / 2], way[way.size() / 2 + 1])
        for i in 20:
            await process_frame
        await RenderingServer.frame_post_draw
        view.get_texture().get_image().save_png(picture)
    print("THEO_PACE ", JSON.stringify({"frames": n, "ms": snappedf(sum / n, 0.01), "worst_1_percent_ms": snappedf(worst / tail, 0.01),
        "median_ms": snappedf(times[n / 2], 0.01), "median_gpu_ms": snappedf(gpu[n / 2], 0.01), "render_cpu_ms": snappedf(cpu / n, 0.01),
        "waited": late, "draw_calls": int(draws / n), "without_shadows": int(seen / n), "triangles": int(faces / n),
        "load_ms": {"read": (read - begin) / 1000, "add": (added - read) / 1000, "first_frame": (first - added) / 1000},
        "adapter": RenderingServer.get_video_adapter_name()}))
    quit(0)

# Look around in every room with and without the culling behind walls. Both
# pictures must be the same.
func hidden(view: SubViewport, camera: Camera3D, area: Node, way: Array[Vector3]) -> void:
    if area.has_node("Lights"):
        area.get_node("Lights").flicker = false
    if area.has_node("Grass"):
        area.get_node("Grass").material.set_shader_parameter("wind", Vector2.ZERO)
    var worst := 0.0
    var bad := []
    var saved := [0, 0]
    for i in way.size():
        for turn in 4:
            camera.position = way[i]
            camera.rotation = Vector3(0, turn * PI / 2.0 + 0.3, 0)
            await around(area, INF)
            var shots: Array[Image] = []
            for k in 2:
                view.use_occlusion_culling = k == 1
                for wait in (24 if k == 0 else 4):
                    await process_frame
                await RenderingServer.frame_post_draw
                saved[k] += RenderingServer.viewport_get_render_info(view.get_viewport_rid(), RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME)
                shots.append(view.get_texture().get_image())
            var a := shots[0].get_data()
            var b := shots[1].get_data()
            var count := 0
            for j in range(0, a.size(), 28):
                if absi(a[j] - b[j]) > 24:
                    count += 1
            var share := count * 28.0 / a.size()
            worst = maxf(worst, share)
            if share > 0.0005:
                bad.append([i, turn, snappedf(share, 0.0001)])
    print("THEO_PACE ", JSON.stringify({"views": way.size() * 4, "worst_share": worst, "different": bad, "draw_calls": saved}))
    quit(0)

# Wait for the tiles within these metres of the camera, if there are any.
func around(area: Node, metres: float) -> bool:
    var tiles := area.get_node_or_null("Tiles")
    if tiles == null or (metres < INF and tiles.complete(metres)):
        return false
    await process_frame
    var begin := Time.get_ticks_msec()
    while not tiles.complete(metres) and Time.get_ticks_msec() - begin < 60000:
        await process_frame
    return true

func info(rid: RID, what: int) -> int:
    return RenderingServer.viewport_get_render_info(rid, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, what) \
        + RenderingServer.viewport_get_render_info(rid, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_SHADOW, what)

func route(area: Node) -> Array[Vector3]:
    var rooms: Array[Vector3] = []
    var door = null
    if area.has_node("Rooms"):
        for building in area.get_node("Rooms").get_children():
            for room in building.get_children():
                if room.name == "entrance":
                    door = room.global_position
                else:
                    rooms.append(room.global_position)
    if rooms.is_empty():
        return [Vector3(-60, 12, 60), Vector3(0, EYE, 0), Vector3(60, 6, -60), Vector3(-60, 6, -60), Vector3(-60, 12, 60)]
    var middle := Vector3.ZERO
    for p in rooms:
        middle += p / rooms.size()
    var far := 0.0
    for p in rooms:
        far = maxf(far, Vector2(p.x - middle.x, p.z - middle.z).length())
    var way: Array[Vector3] = []
    for i in 13:
        var angle := TAU * i / 12.0 + PI / 2.0
        way.append(middle + Vector3(cos(angle), 0, sin(angle)) * (far + 25.0) + Vector3.UP * 6.0)
    var at: Vector3 = door if door != null else way[0]
    if door != null:
        way.append(at + Vector3(0, EYE, 12))
        way.append(at + Vector3.UP * EYE)
    # Always on to the nearest room.
    while not rooms.is_empty():
        var best := 0
        for i in rooms.size():
            if at.distance_squared_to(rooms[i]) < at.distance_squared_to(rooms[best]):
                best = i
        at = rooms[best]
        rooms.remove_at(best)
        way.append(at + Vector3.UP * EYE)
    return way
