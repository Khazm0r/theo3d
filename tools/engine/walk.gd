extends SceneTree
# Walk through an exported area with a real CharacterBody3D, 1.8 m tall and
# 0.7 m wide. First a flood fill finds the floor that a person can reach from
# the start, then the body walks to every goal under gravity.
# Goals are the rooms of a building (markers below "Rooms"), the start is its
# entrance. Arguments after "--" for other areas, in metres as in TheoScript:
#   start=x,y,z goal=x,y,z [goal=...] cell=0.25 radius=0.35
# reach=60 keeps the search within these metres of the start.
# An area in tiles loads them around the body, which waits for the nearest.
# Doors and seats come on top of the rooms: door=x,y,z seat=x,y,z,radius
# and seat=x,y,z,radius,snap on the terrain.

const HEIGHT := 1.8
const SPEED := 3.0
const STEP := 1.0 / 60.0
const LIMIT := 1200000
const ASIDE: Array[Vector2] = [Vector2.ZERO,
    Vector2(0.06, 0), Vector2(0, 0.06), Vector2(0.06, 0.06), Vector2(0.06, -0.06),
    Vector2(-0.06, 0), Vector2(0, -0.06), Vector2(-0.06, -0.06), Vector2(-0.06, 0.06),
    Vector2(0.12, 0), Vector2(0, 0.12), Vector2(0.12, 0.12), Vector2(0.12, -0.12),
    Vector2(-0.12, 0), Vector2(0, -0.12), Vector2(-0.12, -0.12), Vector2(-0.12, 0.12)]

var cell := 0.25
var radius := 0.35
# Goals of each kind, and doors that lead to no ground.
var kinds := {"room": 0, "door": 0, "seat": 0, "outside": 0}
var reach := INF
var squeezed := false
var space: PhysicsDirectSpaceState3D
var body: CharacterBody3D
var capsule := CapsuleShape3D.new()
var nodes: Array[Vector3] = []
var parent := PackedInt32Array()
var depth := PackedInt32Array()
var spots: Array[Vector2i] = []
var seen := {}
var origin := Vector3.ZERO
# Places where the body got stuck. Another way may lead around them.
var blocked := {}
var metres := 0.0
# Doors and gates with the reach of their leaves, and how many were opened.
var doors := []
var opened := 0
var missed := 0
# The node `Tiles` of the area, if it has one.
var stream: Node

func theo(text: String) -> Vector3:
    var p := text.split_floats(",")
    return Vector3(p[0], p[2] if p.size() > 2 else 0.0, -p[1])

func _initialize() -> void:
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene:
        quit(3)
        return
    var area := scene.instantiate()
    # Nothing is drawn here.
    area.set_script(null)
    # Lamps and grass belong to that script, a walk needs neither.
    for part in area.get_children():
        if part.name == "Tiles":
            follow(part)
            # Only what a body can touch.
            stream.tiles = stream.tiles.filter(func(t): return str(t[0]).ends_with("_solid.tscn"))
        else:
            part.set_script(null)
    root.add_child(area)
    run.call_deferred(area)

func run(area: Node) -> void:
    for i in 3:
        await physics_frame
    space = root.world_3d.direct_space_state
    find_doors()
    var start = null
    # Name, middle of the floor and half the size of each goal.
    var goals := []
    var extra := []
    var known := {}
    for arg in OS.get_cmdline_user_args():
        var pair := arg.split("=")
        match pair[0]:
            "start": start = theo(pair[1])
            "goal": goals.append([pair[1], theo(pair[1]), Vector3(0.6, 0, 0.6), 0.0])
            "cell": cell = float(pair[1])
            "reach": reach = float(pair[1])
            "radius": radius = float(pair[1])
            # Both rooms of a doorway name it. Outside there may be no ground.
            "door": extra.append(["door at " + pair[1], theo(pair[1]), Vector3(0.45, 0, 0.45), 0.0])
            "seat":
                var far := float(pair[1].get_slice(",", 3)) + 0.55
                var place := theo(pair[1])
                if pair[1].ends_with(",snap"):
                    place.y = lowest(place)
                extra.append(["seat at " + pair[1], place, Vector3(far, 0, far), 0.0])
    capsule.radius = radius + 0.01
    capsule.height = HEIGHT
    if goals.is_empty() and area.has_node("Rooms"):
        for building in area.get_node("Rooms").get_children():
            for room in building.get_children():
                if room.name == "entrance":
                    if start == null:
                        start = room.global_position
                    continue
                var size: Vector3 = room.get_meta("size")
                goals.append([String(room.name), room.global_position, size * 0.5, room.global_rotation.y])
    kinds["room"] = goals.size()
    for goal in extra:
        # A roof or a cellar deep below a door is no ground either.
        if goal[0].begins_with("door") and ground(goal[1] + Vector3.UP, 1.2) == null:
            kinds["outside"] += 1
            continue
        if not known.has(goal[1]):
            known[goal[1]] = true
            kinds[goal[0].left(4)] += 1
            goals.append(goal)
    if goals.is_empty():
        finish(["no rooms and no goal="], 0)
        return
    if start == null:
        start = goals[0][1]
    await around(start, wide())
    await open_at(start)
    var begin = ground(start + Vector3.UP * 1.0, 3.0)
    if begin == null or not fits(begin):
        # Beside furniture or a column, for example.
        begin = null
        for i in 200:
            var angle := i * 2.4
            var p: Vector3 = start + Vector3(cos(angle), 0, sin(angle)) * 0.05 * i
            var q = ground(p + Vector3.UP * 1.0, 3.0)
            if q != null and fits(q):
                begin = q
                break
    if begin == null:
        finish(["no room to stand at the start"], 0)
        return
    origin = begin
    await search(begin, Vector2i.ZERO)
    var failed := []
    body = CharacterBody3D.new()
    var hull := CollisionShape3D.new()
    var shape := CapsuleShape3D.new()
    shape.radius = radius
    shape.height = HEIGHT
    hull.shape = shape
    hull.position.y = HEIGHT * 0.5
    body.add_child(hull)
    body.position = nodes[0] + Vector3.UP * 0.05
    root.add_child(body)
    await physics_frame
    var at := 0
    var reached := 0
    for goal in goals:
        var stuck = null
        var done := false
        for attempt in 25:
            var best := nearest(goal)
            if best < 0:
                break
            stuck = await walk(path(at, best))
            if stuck == null:
                at = best
                done = true
                break
            blocked[key(spots[missed].x, nodes[missed].y, spots[missed].y)] = true
            # Go on from the last free place before it.
            var last := parent[missed] if parent[missed] >= 0 else missed
            for i in nodes.size():
                if nodes[i].distance_squared_to(body.position) < nodes[last].distance_squared_to(body.position) and i != missed:
                    last = i
            var from := nodes[last]
            await around(from, wide())
            await search(from, spots[last])
            at = 0
        if done:
            reached += 1
        elif stuck != null:
            var p: Vector3 = stuck
            failed.append("stuck on the way to %s at %.2f,%.2f,%.2f" % [goal[0], p.x, -p.z, p.y])
        else:
            failed.append("no way to %s" % goal[0])
    finish(failed, reached)

# Lead the tiles by hand and make things solid as far as the search goes.
func follow(tiles: Node) -> void:
    stream = tiles
    stream.automatic = false
    for t in stream.tiles:
        t[4] = maxf(t[4], wide())

# Metres that a search can get away from its start.
func wide() -> float:
    return minf(1.5 * reach, sqrt(0.5 * LIMIT) * cell) + 5.0

# Wait until the tiles within these metres of a place are there.
func around(at: Vector3, far: float) -> void:
    if stream == null:
        return
    stream.eye = stream.to_local(at)
    if stream.complete(far):
        return
    var begin := Time.get_ticks_msec()
    while not stream.complete(far) and Time.get_ticks_msec() - begin < 60000:
        await process_frame
    # New shapes count from the next step of the physics on.
    await physics_frame
    await physics_frame
    find_doors()

# A way along the grid comes first. A body walks it best and it is found fast.
func nearest(goal: Array) -> int:
    var best := closest(goal)
    if best < 0 and not squeezed:
        squeezed = true
        grow(ASIDE)
        best = closest(goal)
    return best

func closest(goal: Array) -> int:
    var best := -1
    var near := INF
    for i in nodes.size():
        var local: Vector3 = (nodes[i] - goal[1]).rotated(Vector3.UP, -goal[3])
        if absf(local.x) > goal[2].x or absf(local.z) > goal[2].z or absf(local.y) > 0.5:
            continue
        var d := local.length_squared()
        if d < near:
            near = d
            best = i
    return best

func finish(failed: Array, reached: int) -> void:
    print("THEO_WALK ", JSON.stringify({"failed": failed, "reached": reached,
        "cells": nodes.size(), "goals": kinds, "doors": opened, "metres": snappedf(metres, 0.1)}))
    quit(1 if failed else 0)

# The height of the terrain, below all that stands on it.
func lowest(at: Vector3) -> float:
    var from := at + Vector3.UP * 500
    var height := at.y
    for i in 32:
        var ray := PhysicsRayQueryParameters3D.create(from, at + Vector3.DOWN * 500)
        var hit := space.intersect_ray(ray)
        if hit.is_empty():
            break
        height = hit.position.y
        from = hit.position + Vector3.DOWN * 0.02
    return height

# A ray can slip through the seam of two floors that only touch, so there are two.
func ground(from: Vector3, deep: float):
    var best = null
    for off in [Vector3.ZERO, Vector3(0.017, 0, 0.011)]:
        var a: Vector3 = from + off
        var ray := PhysicsRayQueryParameters3D.create(a, a + Vector3.DOWN * deep)
        if body:
            ray.exclude = [body.get_rid()]
        var hit := space.intersect_ray(ray)
        if hit and (best == null or hit.position.y > best.y):
            best = Vector3(from.x, hit.position.y, from.z)
    return best

func fits(foot: Vector3) -> bool:
    var query := PhysicsShapeQueryParameters3D.new()
    query.shape = capsule
    if body:
        query.exclude = [body.get_rid()]
    # On a slope a round foot floats a little above the ground below it.
    query.transform.origin = foot + Vector3.UP * (HEIGHT * 0.5 + 0.12)
    return space.intersect_shape(query, 1).is_empty()

# Whatever swings or slides beside the way. A lid does not.
func find_doors() -> void:
    # Tiles bring doors along and take them away again.
    doors = doors.filter(func(d): return is_instance_valid(d[0]) and d[0].is_inside_tree())
    var known := doors.map(func(d): return d[0])
    for thing in get_nodes_in_group("theo_use"):
        if thing in known or not thing.has_method("set_open"):
            continue
        var far := 0.0
        for move in thing.moves:
            if move[1] == "slide":
                far = maxf(far, 0.8)
            elif absf(move[2].y) > 0.99:
                for hull in thing.get_node(NodePath(move[0])).find_children("*", "CollisionShape3D", false, false):
                    far = maxf(far, Vector2(hull.position.x, hull.position.z).length() + 0.5 * hull.shape.size.x)
        if far > 0.0:
            doors.append([thing, far])

# A person knows that doors open, so the search sees all of them open.
func search(begin: Vector3, spot: Vector2i) -> void:
    if doors.is_empty():
        flood(begin, spot)
        return
    var shut := doors.filter(func(d): return not d[0].is_open)
    for d in shut:
        d[0].set_open(true)
    for i in 2:
        await physics_frame
    flood(begin, spot)
    for d in shut:
        d[0].set_open(false)
    for i in 2:
        await physics_frame

# The way often begins in a doorway, where the closed leaves are.
func open_at(start: Vector3) -> void:
    var near := doors.filter(func(d): return not d[0].is_open and d[0].global_position.distance_to(start) < d[1] + radius)
    for d in near:
        d[0].set_open(true)
        opened += 1
    if near:
        for i in 2:
            await physics_frame

# Open the doors ahead from where their leaves pass in front of the body.
func open_doors() -> void:
    for d in doors:
        var thing: Node3D = d[0]
        if thing.is_open or thing.global_position.distance_to(body.position) > d[1] + radius + 0.6:
            continue
        thing.open()
        opened += 1
        if thing.is_open:
            await thing.moved

func key(x: int, y: float, z: int) -> Vector3i:
    return Vector3i(x, roundi(y / 0.8), z)

func flood(begin: Vector3, spot: Vector2i) -> void:
    nodes = [begin]
    parent = PackedInt32Array([-1])
    depth = PackedInt32Array([0])
    spots = [spot]
    seen = blocked.duplicate()
    seen[key(spot.x, begin.y, spot.y)] = true
    squeezed = false
    grow([Vector2.ZERO])

func grow(beside: Array[Vector2]) -> void:
    var i := 0
    while i < nodes.size() and nodes.size() < LIMIT:
        var p := nodes[i]
        for d in [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]:
            var s: Vector2i = spots[i] + d
            if maxi(absi(s.x), absi(s.y)) * cell > reach or seen.has(key(s.x, p.y, s.y)):
                continue
            var q = tread(p, Vector3(origin.x + s.x * cell, 0, origin.z + s.y * cell), beside)
            if q == null or seen.has(key(s.x, q.y, s.y)):
                continue
            seen[key(s.x, q.y, s.y)] = true
            nodes.append(q)
            parent.append(i)
            depth.append(depth[i] + 1)
            spots.append(s)
        i += 1

# The next place to stand from here, at most a hand's breadth beside the grid,
# so that no gap wide enough for a body is missed.
func tread(p: Vector3, to: Vector3, beside: Array[Vector2]):
    for off in beside:
        var x: float = to.x + off.x
        var z: float = to.z + off.y
        var q = ground(Vector3(x, p.y + 0.6, z), 1.2)
        if q == null or absf(q.y - p.y) > cell + 0.03:
            continue
        # A slope passes through the middle of both, the edge of a step does not.
        var mid = ground((p + q) * 0.5 + Vector3.UP * 0.6, 1.2)
        if mid != null and absf(mid.y - (p.y + q.y) * 0.5) <= 0.06 and fits(q):
            return q
    return null

# Along the tree of the flood fill, over the last common place.
func path(a: int, b: int) -> Array[int]:
    var up: Array[int] = []
    var down: Array[int] = []
    while a != b:
        if depth[a] >= depth[b]:
            up.append(a)
            a = parent[a]
        else:
            down.append(b)
            b = parent[b]
    up.append(a)
    down.reverse()
    up.append_array(down)
    return up

# Null, or the place where the body got stuck.
func walk(way: Array[int]):
    var steps := 0
    for i in way:
        var target := nodes[i]
        await around(body.position, 20.0)
        var tries := 0
        await open_doors()
        while true:
            var gap := target - body.position
            var high := gap.y
            gap.y = 0.0
            if gap.length() < 0.06 and absf(high) < 0.5:
                break
            tries += 1
            if tries > 150 or body.position.y < target.y - 2.0:
                missed = i
                return body.position
            # move_and_slide takes the time of a physics frame.
            var flat := gap.limit_length(SPEED * STEP) / STEP
            var fall := body.velocity.y - 9.8 * STEP if not body.is_on_floor() else -0.5
            body.velocity = Vector3(flat.x, fall, flat.z)
            var before := body.position
            body.move_and_slide()
            metres += (body.position - before).length()
            steps += 1
            if steps % 2000 == 0:
                await physics_frame
    return null
