extends SceneTree
# Run an exported area with its own scripts, as a game does, and wait until
# all surfaces are finished. No picture, so it works without a screen.

const PATIENCE := 60000

func _initialize() -> void:
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene:
        quit(3)
        return
    var camera := Camera3D.new()
    root.add_child(camera)
    camera.make_current()
    var area := scene.instantiate()
    root.add_child(area)
    wait.call_deferred(area, camera)

func wait(area: Node3D, camera: Camera3D) -> void:
    var failed := []
    if not area.has_method("settled"):
        failed.append("world.gd does not run")
    var begin := Time.get_ticks_msec()
    await process_frame
    while failed.is_empty() and not area.settled():
        await process_frame
        if Time.get_ticks_msec() - begin > PATIENCE:
            failed.append("settled() stays false")
    var time := Time.get_ticks_msec() - begin
    # Lamps, details and water follow the camera.
    for i in 60:
        camera.position = Vector3(sin(i * 0.1), 0.05, cos(i * 0.1)) * float(i)
        await process_frame
    var meshes := 0
    for node in area.find_children("*", "MultiMeshInstance3D", true, false):
        if node.multimesh and node.multimesh.mesh:
            meshes += 1
    if meshes == 0:
        failed.append("nothing to draw")
    if area.has_node("Grass"):
        failed.append_array(blades(area.get_node("Grass")))
    print("THEO_SETTLE ", JSON.stringify({"failed": failed, "ms": time, "meshes": meshes}))
    quit(1 if failed else 0)

# A farther chunk of grass has the first blades of a nearer one, so nobody
# sees the change. At the end of its reach the grass has the colour of the soil.
func blades(grass: Node3D) -> Array:
    var failed := []
    if grass._chunks.is_empty():
        failed.append("no grass around the camera")
    if grass.material.get_shader_parameter("soil")[3] != 1.0:
        failed.append("the grass does not know its soil")
    for density in [0.5, 1.0, 2.0]:
        grass.density = density
        for level in range(1, grass.LEVELS.size()):
            if grass._from(level) <= grass._from(level - 1) \
                or density * grass._share(grass._from(level)) > grass.LEVELS[level]:
                failed.append("level %d of the grass starts too early" % level)
    var last := {}
    for level: int in grass._meshes.size():
        var arrays: Array = grass._meshes[level].surface_get_arrays(0)
        var here := {}
        for i in arrays[Mesh.ARRAY_VERTEX].size():
            var p: Vector3 = arrays[Mesh.ARRAY_VERTEX][i]
            if p.y == 0.0:
                here[Vector2(p.x, p.z)] = arrays[Mesh.ARRAY_TEX_UV][i].y
        for root in here:
            if level > 0 and last.get(root) != here[root]:
                failed.append("level %d of the grass has other blades" % level)
                break
        last = here
    return failed
