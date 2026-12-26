extends SceneTree
# Look at the marks of an exported area with real shapes, then let a capsule
# walk along each route with `examples/godot/patrol.gd`.

const HEIGHT := 1.8
const RADIUS := 0.35
const SPEED := 3.0

func _initialize() -> void:
    Engine.time_scale = 8.0
    Engine.physics_ticks_per_second = 480
    Engine.max_physics_steps_per_frame = 64
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene:
        quit(3)
        return
    var camera := Camera3D.new()
    root.add_child(camera)
    camera.make_current()
    var area := scene.instantiate()
    root.add_child(area)
    test.call_deferred(area, camera)

func test(area: Node3D, camera: Camera3D) -> void:
    var failed := []
    var kinds := {}
    var marks := area.get_node_or_null("Marks")
    if not marks:
        print("THEO_MARKS ", JSON.stringify({"failed": ["no node Marks"]}))
        quit(1)
        return
    await physics_frame
    await physics_frame
    var routes := get_nodes_in_group("theo_route")
    for mark: Node3D in get_nodes_in_group("theo_marks"):
        var kind: String = mark.get_meta("kind", "")
        kinds[kind] = kinds.get(kind, 0) + 1
        if not mark.is_in_group("theo_" + kind):
            failed.append(mark.name + " is not in its group")
        if mark in routes:
            continue
        await near(area, camera, mark.global_position)
        if kind in ["start", "enemy", "rest", "camp"]:
            var why := stands(area, mark.global_position)
            if why:
                failed.append("%s %s" % [mark.name, why])
    var walked := {}
    for path: Path3D in routes:
        await near(area, camera, path.global_transform * path.curve.get_point_position(0))
        var long := path.curve.get_baked_length()
        var at := 0.0
        while at < long:
            var why := stands(area, path.global_transform * path.curve.sample_baked(at))
            if why:
                failed.append("%s %s after %.1f m" % [path.name, why, at])
                break
            at += 0.25
        var gone: float = await walk(area, path, failed)
        walked[path.name] = snappedf(gone, 0.1)
    print("THEO_MARKS ", JSON.stringify({"failed": failed, "kinds": kinds, "walked": walked}))
    quit(1 if failed else 0)

# Tiles become solid around the camera.
func near(area: Node3D, camera: Camera3D, at: Vector3) -> void:
    camera.global_position = at + Vector3.UP * 1.6
    if area.has_node("Tiles"):
        for i in 2:
            await process_frame
        var begin := Time.get_ticks_msec()
        while not area.get_node("Tiles").settled() and Time.get_ticks_msec() - begin < 60000:
            await process_frame
        await physics_frame
        await physics_frame

# Empty if a person has ground under the feet and nothing in the body.
func stands(area: Node3D, at: Vector3) -> String:
    var space := area.get_world_3d().direct_space_state
    var ray := PhysicsRayQueryParameters3D.create(at + Vector3.UP * 0.5, at + Vector3.DOWN * 0.3)
    if space.intersect_ray(ray).is_empty():
        return "has no ground"
    var query := PhysicsShapeQueryParameters3D.new()
    var capsule := CapsuleShape3D.new()
    capsule.radius = RADIUS - 0.03
    capsule.height = HEIGHT - 0.25
    query.shape = capsule
    query.transform.origin = at + Vector3.UP * (0.25 + 0.5 * capsule.height)
    return "" if space.intersect_shape(query, 1).is_empty() else "stands in something"

# There and back, or once around.
func walk(area: Node3D, path: Path3D, failed: Array) -> float:
    var body := CharacterBody3D.new()
    body.set_script(load("res://models/area/patrol.gd"))
    body.speed = SPEED
    var shape := CollisionShape3D.new()
    var capsule := CapsuleShape3D.new()
    capsule.radius = RADIUS - 0.03
    capsule.height = HEIGHT
    shape.shape = capsule
    shape.position.y = 0.5 * HEIGHT
    body.add_child(shape)
    area.add_child(body)
    body.follow(path)
    body.position.y += 0.05
    var stops := [0]
    body.arrived.connect(func(_seconds: float) -> void: stops[0] += 1)
    var long := path.curve.get_baked_length()
    var goal := long if path.get_meta("closed") else 2.0 * long
    var rests := 0.0
    for wait: Array in path.get_meta("waits"):
        rests += 2.0 * float(wait[1])
    var time := 0.0
    var gone := 0.0
    var last: Vector3 = body.global_position
    while gone < 0.93 * goal:
        await physics_frame
        time += 1.0 / 60.0
        var here: Vector3 = body.global_position
        gone += Vector2(here.x - last.x, here.z - last.z).length()
        last = here
        if time > 2.0 * goal / SPEED + rests + 5.0 or here.y < -500.0:
            failed.append("%s: the capsule got stuck at %s after %.1f of %.1f m" % [path.name, here, gone, goal])
            break
    if stops[0] == 0 and path.get_meta("waits").size() > 1:
        failed.append("%s: nobody waited" % path.name)
    body.free()
    return gone
