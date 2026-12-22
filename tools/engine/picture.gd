extends SceneTree
# One picture of an exported stage, independent of the window size.
# Arguments after "--": width, height, output file.

func _initialize() -> void:
    var args := OS.get_cmdline_user_args()
    var scene := load("res://models/area/world.tscn") as PackedScene
    if not scene or args.size() != 3:
        quit(3)
        return
    var view := SubViewport.new()
    view.size = Vector2i(int(args[0]), int(args[1]))
    view.own_world_3d = true
    view.msaa_3d = Viewport.MSAA_4X
    view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
    root.add_child(view)
    var area := scene.instantiate()
    view.add_child(area)
    take(view, area, args[2])

func take(view: SubViewport, area: Node, file: String) -> void:
    # The patterns start only after the area is ready.
    await process_frame
    await process_frame
    var start := Time.get_ticks_msec()
    while area.has_method("settled") and not area.settled():
        if Time.get_ticks_msec() - start > 60000:
            push_error("The surfaces of the area did not settle within a minute.")
            quit(5)
            return
        await process_frame
    # Shadows, mist and reflections need a few frames to settle.
    for i in 40:
        await process_frame
    await RenderingServer.frame_post_draw
    var image := view.get_texture().get_image()
    if not image or image.save_png(file) != OK:
        quit(4)
        return
    print("THEO_PICTURE ", RenderingServer.get_video_adapter_name())
    quit(0)
