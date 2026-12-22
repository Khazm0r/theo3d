extends Node3D
## Plays the scene clip of the figures from Anima. Each figure remains an
## ordinary node with all of its clips, so a game can take over at any time.

signal finished

@export var clip: StringName
## Off, the figures wait in the first pose until restart() or player.play().
@export var autoplay := true
## A standing figure repeats its clip. A walk, cast or duel plays once.
@export var repeat := false
## Clip to continue with once the figures have arrived.
@export var rest: StringName
## Where the figures stand after the scene clip, by name, in this space.
@export var arrivals: Dictionary = {}
var player: AnimationPlayer
var _start: Dictionary = {}

func _ready() -> void:
    for item in find_children("*", "AnimationPlayer", true, false):
        player = item
    if player == null or not player.has_animation(clip):
        push_error("Missing figure clip " + clip)
        return
    for item in find_children("*", "Node3D", true, false):
        _start[item] = item.transform
    if repeat:
        player.get_animation(clip).loop_mode = Animation.LOOP_LINEAR
    player.animation_finished.connect(_on_finished)
    restart()
    if not autoplay:
        player.pause()

## The placed node of a figure, by its name in the script.
func figure(id: String) -> Node3D:
    return get_node_or_null("Anima_" + id) as Node3D

func restart() -> void:
    _reset()
    player.play(clip)
    player.seek(0.0, true)

func _reset() -> void:
    for item in _start:
        item.transform = _start[item]
        if item is Skeleton3D:
            item.reset_bone_poses()

func _on_finished(played: StringName) -> void:
    if played != clip:
        return
    # The scene clip carries the body away from its node. Move the node to the
    # destination, so that its position is right for the game from here on.
    if rest != &"" and player.has_animation(rest):
        _reset()
        for id in arrivals:
            figure(id).position = arrivals[id]
        var idle := player.get_animation(rest)
        idle.loop_mode = Animation.LOOP_LINEAR
        player.play(rest)
        player.seek(fmod(player.get_animation(clip).length, idle.length), true)
    finished.emit()
