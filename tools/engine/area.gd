extends SceneTree
# Verify actual imported surfaces and camera pose. No rendering required.

func theo_position(p: Array) -> Vector3:
    return Vector3(p[0], p[2], -p[1])

func _initialize() -> void:
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene:
        quit(3)
        return
    var node := scene.instantiate()
    root.add_child(node)
    call_deferred("verify", node)

func verify(node: Node) -> void:
    var text := FileAccess.get_file_as_string("res://models/area/review.json")
    var expected: Dictionary = JSON.parse_string(text)
    var errors := PackedStringArray()
    var total := 0
    var instances := 0
    var normal_maps := 0
    var albedos := 0
    var lights := 0
    var bodies := 0
    var water := 0
    var unique := {}
    for child in node.find_children("*", "", true, false):
        if child is Light3D:
            lights += 1
        if child is CollisionShape3D:
            bodies += 1
        if not (child is MultiMeshInstance3D and child.multimesh):
            continue
        if not child.visible:
            errors.append("hidden batch")
        var mesh: Mesh = child.multimesh.mesh
        if not unique.has(mesh):
            var facets := 0
            for i in mesh.get_surface_count():
                facets += int(mesh.surface_get_array_index_len(i) / 3)
                var mat := mesh.surface_get_material(i)
                if mat is BaseMaterial3D:
                    if mat.normal_enabled and mat.normal_texture:
                        normal_maps += 1
                    if mat.albedo_texture:
                        albedos += 1
                elif mat is ShaderMaterial and not mat.has_meta("theo_surface"):
                    water += 1
            unique[mesh] = facets
        instances += child.multimesh.instance_count
        total += child.multimesh.instance_count * int(unique[mesh])
    var camera := node.get_node_or_null("TheoCamera") as Camera3D
    var first: Dictionary = expected.views[0]
    if not camera or not camera.is_current():
        errors.append("missing current camera")
    else:
        var eye := theo_position(first.eye)
        if not camera.position.is_equal_approx(eye):
            errors.append("camera position")
        if first.target != null:
            var direction := eye.direction_to(theo_position(first.target))
            if direction.dot(-camera.basis.z) < 0.99999:
                errors.append("camera direction")
        if expected.studio.fov != null and not is_equal_approx(camera.fov, float(expected.studio.fov)):
            errors.append("vertical field of view")
    if instances != int(expected.instances) or total != int(expected.triangles):
        errors.append("placement or triangle count")
    if lights != int(expected.studio.lights):
        errors.append("light count")
    if not node.get("full_detail"):
        errors.append("expected --godot-stage")
    if normal_maps < int(expected.surfaces.normal_models) or albedos < int(expected.surfaces.baked_models):
        errors.append("missing material maps")
    if expected.has("colliders") and bodies != int(expected.colliders):
        errors.append("collision count")
    var results := {"failed": errors, "instances": instances, "triangles": total, "lights": lights,
        "normal_surfaces": normal_maps, "albedo_surfaces": albedos, "colliders": bodies, "water_shaders": water}
    print("THEO_AREA ", JSON.stringify(results))
    quit(0 if errors.is_empty() else 4)
