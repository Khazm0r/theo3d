extends SceneTree
# Play the scene clip of the imported figures step by step. No rendering required.

const STEP := 1.0 / 60.0
var ended := 0

func _initialize() -> void:
    var scene := load("res://models/scene/world.tscn") as PackedScene
    if not scene:
        quit(3)
        return
    var node := scene.instantiate()
    root.add_child(node)
    call_deferred("verify", node)

func skeletons(node: Node) -> Array[Skeleton3D]:
    var found: Array[Skeleton3D] = []
    for item in node.find_children("*", "Skeleton3D", true, false):
        found.append(item)
    return found

# Every joint in world space, for all figures.
func pose(bodies: Array[Skeleton3D]) -> PackedVector3Array:
    var points := PackedVector3Array()
    for body in bodies:
        for i in body.get_bone_count():
            points.append(body.global_transform * body.get_bone_global_pose(i).origin)
    return points

func center(points: PackedVector3Array) -> Vector3:
    var sum := Vector3.ZERO
    for p in points:
        sum += p
    return sum / points.size()

func farthest(a: PackedVector3Array, b: PackedVector3Array) -> float:
    var most := 0.0
    for i in a.size():
        most = maxf(most, a[i].distance_to(b[i]))
    return most

func verify(node: Node) -> void:
    var errors := PackedStringArray()
    var actors := node.get_node_or_null("Actors")
    if not actors or not actors.get("player"):
        errors.append("missing figures")
        report({}, errors)
        return
    var player: AnimationPlayer = actors.player
    var bodies := skeletons(actors)
    if bodies.is_empty():
        errors.append("missing skeleton")
        report({}, errors)
        return
    if not actors.is_connected("finished", _ended):
        actors.connect("finished", _ended)
    if player.current_animation != String(actors.clip):
        errors.append("clip does not start by itself")
    player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
    actors.restart()
    var first := pose(bodies)
    var last := first
    var low := INF
    var fastest := 0.0
    var length := player.get_animation(actors.clip).length
    var frames := ceili(length / STEP) + 2
    var jump := 0.0
    var moved := 0.0
    for i in frames:
        player.advance(STEP)
        var now := pose(bodies)
        var change := farthest(now, last)
        if ended > 0 and jump == 0.0:
            jump = change
        else:
            fastest = maxf(fastest, change)
        moved = maxf(moved, change)
        for p in now:
            low = minf(low, p.y)
        last = now
    if moved < 0.0001:
        errors.append("figures do not move")
    var expected := 0 if actors.repeat else 1
    if ended != expected:
        errors.append("finished was sent %d times" % ended)
    if actors.repeat and not player.is_playing():
        errors.append("standing figure stopped")
    var off := 0.0
    if actors.rest != &"":
        if player.current_animation != String(actors.rest):
            errors.append("missing rest clip")
        for id in actors.arrivals:
            var place: Vector3 = actors.arrivals[id]
            if not actors.figure(id).position.is_equal_approx(place):
                errors.append("node is not at its destination")
            var middle := center(last)
            off = maxf(off, Vector2(middle.x - place.x, middle.z - place.z).length())
        if off > 0.35:
            errors.append("body is away from its node")
    actors.restart()
    var again := farthest(pose(bodies), first)
    if again > 0.001:
        errors.append("restart changes the start")
    var joints := 0
    for body in bodies:
        joints += body.get_bone_count()
    report({"figures": bodies.size(), "joints": joints, "clip": String(actors.clip), "seconds": length,
        "way": center(first).distance_to(center(last)), "jump_at_end": jump, "largest_step": fastest,
        "lowest_joint": low, "off_center": off, "restart_error": again, "rest": String(actors.rest)}, errors)

func _ended() -> void:
    ended += 1

func report(data: Dictionary, errors: PackedStringArray) -> void:
    data["engine"] = Engine.get_version_info().string
    data["errors"] = errors
    data["failed"] = not errors.is_empty()
    print("THEO_ACTORS ", JSON.stringify(data))
    quit(1 if data.failed else 0)
