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
    print("THEO_SETTLE ", JSON.stringify({"failed": failed, "ms": time, "meshes": meshes}))
    quit(1 if failed else 0)
