# Check a finished area

Theo looks at an area the way a player would and says what is wrong, where, and which line to change. The first step needs no engine and runs with every build. The second one walks through the area in Godot.

## In every receipt

`theo script AREA.ths --check` lists the findings under `hints`, before the [modelling slips](theoscript.md#hints).

```json
{"why":"narrow","line":49,"at":[0,-1.3,0],"size":0.48,"model":"Crate","room":"Rear","fix":"a person needs 0.75 m, move Crate 0.32 m aside or widen"}
```

| `why` | Meaning |
| --- | --- |
| `unreachable` `blocked` | No way from the entrance to a room or along a `path`. `blocked` names what stands in it. |
| `narrow` `low` `step` | The only way is too tight, too low or too steep for a person of 1.8 m and 0.7 m width. |
| `hole` | The sky shows through floor, roof or a slit in a wall of a closed room. |
| `dark` | A room without window, lamp or `glow`. |
| `floating` `sunken` `inside` | A thing hangs in the air, lies in the ground or in a wall, runs through another one or stands there twice. |
| `odd` | A thing that does not belong where it stands, see [things in odd places](#things-in-odd-places). |
| `mark` | A [mark](theoscript.md#marks-for-the-game) of the script stands in something, in water or out of reach, or fewer were found than `marks` asks for. |
| `buried` | A plant or stone lies below the ground, or a tree stands in it by more than half. Most often `snap=true` is missing. A tree in the air is `floating`. |
| `exposed` | A room below the ground, such as one of a dungeon or a cellar wider than its house, shows above it. `size` is how far. |
| `flicker` | Two materials share one plane. |
| `flooded` | Water or lava of a lake, stream, sea or swamp stands in a room. `size` is how far it reaches above the floor. |
| `steep` | The sides of a [`hill`](areas.md#hills) are too steep to walk up. |
| `door` | A door, gate or lid hits something before it is open, or blocks the way when it is open. |
| `heavy` | More than 6 million triangles in one view or 6,000 collision boxes. |

* `at` is the place in the unit of the scene, `size` the free width, height or gap there, `line` the line to change, `near` the other thing. Equal findings are one entry with a `count`.
* Rooms are those of a `building`, every `hall`, `cave` and `canyon`, a `plan room`, and any `zone HOUSE NAME x,y,z W,D,H` of your own. `zone HOUSE entrance x,y,z 0,0,0` is where the walk begins. Only models with `colliders=` block the way and carry a person.
* A [ruin](areas.md#ruins) may lose the stairs or the floor of an upper room. That is no finding. The receipt then names it under `closed`, as `{"building":"Keep","room":"Loft","line":9,"at":[7.5,0,4.2]}`, and so does `world.json`. No [mark](theoscript.md#marks-for-the-game) is placed there and the walk below does not go there. Ways on the ground floor of a ruin are checked like all others.
* All findings are advice and change no file. In doubt the check stays silent, so an empty list is no proof. Things inside of plants, rocks and catalog pieces are not reported, nor are lamps that are only badly placed.

## Things in odd places

```json
{"why":"odd","line":14,"at":[7.98,1,0],"model":"Gravestone","room":"Bedroom","fix":"Gravestone stands in a bedroom, a grave belongs in Cemetery (line 13). If meant so: odd=true"}
```

| Reported | Where |
| --- | --- |
| Graves, wells, fountains, trees, carts, boats, campfires, gallows, pillories, market stalls, haystacks, ploughs, beehives, tents, fences | In a room with a roof whose kind does not suit them. A well may stand in a kitchen or cellar, a cart in a barn, a tree in a throne room. |
| Beds, wardrobes, shelves, desks, thrones, stoves, bathtubs | Under the open sky, in a scene that has rooms. A camp or market may have most of them. |
| Anvils, forges, toilets | In a bedroom, dining room, library and the like. |
| Campfires | Right beside a tent, cart, stall, haystack, bed, shelf or curtain. |
| Wells | On or right beside a grave. Elsewhere in a graveyard they are fine. |
| `shelf` `wardrobe` `chest` `stove` `hooks` `throne` of the catalog | With the front to a wall closer than 0.45 m. |

* The name of a model says what it is, in English or German. Its last word decides: `StoneWell`, `well_2` and `Steinbrunnen` are wells, `WellStone` and `Inkwell` are not. A `prefab` or `asset` is what its kind says, whatever its name. Words with two meanings and things below 0.5 m are left out.
* A room is what `furnish=` made of it and what its name says: `Bedroom`, `Throne_Room`, `Schlafzimmer`. If the two differ, both have to find the thing odd. In a room called `Side` or `Hall` without `furnish=` nothing is odd. Yards, gardens and caves count as outside.
* What `furnish` places is never reported.
* Meant so? Add `odd=true` to the placement line, or say with [`fits`](theoscript.md#places-and-what-belongs-there) where a model belongs. `site` names open places such as a graveyard.

## A walk through the engine

```sh
python tools/theo.py walk area.ths --godot PATH_TO_GODOT -o walk01
```

A real `CharacterBody3D` walks to every room, along every `path` and down to every water. The new folder gets `walk.json`, `sheet.jpg` with all pictures in one, and a picture of each room, each place where the body got stuck, the slowest stretch and the worst hitches.

* `closed` names the rooms of ruins that nobody reaches any more. They are no goals. If the engine finds a way there after all, the issue is `open`.
* `issues` adds `stuck`, `unreachable`, `mesh` (nothing to draw), `lamps` (none is lit), `black` (picture without light), `unsettled` and `engine` (errors of scripts and shaders) to the `hints` of the build.
* `frames` measures every frame of a camera on the same way, without a frame limit: average, median, worst 1 percent, time of the graphics card and up to five hitches with their place. Other programs disturb it, so compare runs on a quiet computer. `--max-ms 8` turns a slower average into an issue.
* `--renderer mobile`, `gl_compatibility` or `all`. `--size 1920x1080` sets the window.
* Exit code 0 means nothing to report, 4 that something was found, 2 that it could not run.
* It opens a window, without sound. Options for the engine follow after `--`, such as `-- --screen 1`. The project is temporary and removed afterwards. An area without lights of its own gets a plain sun and sky.

`python tools/engine/settle.py GODOT EXPORT` only runs the scripts of an exported folder and needs no screen. Set `THEO_GODOT` to a Godot 4 executable to include it in `cargo test`. `marks.py` beside it tests the [marks](theoscript.md#marks-for-the-game) with real shapes and lets a capsule walk each patrol.

## The loop for an agent

1. Run `theo script AREA.ths --check`. For each entry change `line` as `fix` says, the first entries first. Repeat until `hints` is empty.
2. Run `walk`. Open `sheet.jpg`, one look is enough for all rooms. Fix `issues` in the same way and go back to 1.
3. Stop when `walk` returns 0 and the pictures look right. If the same entry stays after two changes, look at its picture instead of trying a third number.
