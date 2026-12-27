# Theo3D 1.5.0

[Deutsch](README.de.md) · [TheoScript](#theoscript) · [Examples](examples) · [Changelog](CHANGELOG.md#150) · [MIT](LICENSE)

Theo3D turns short text files into checked 3D models and complete scenes. Describe a place in a few lines, look at the pictures Theo renders, change a line and export the result for Godot or any program that reads glTF. It runs locally on the CPU or a Vulkan GPU and is made for people as well as for coding agents such as Codex and Claude.

![A courtyard in an autumn forest with gothic arcades, a huge fallen bell and a small waterfall](docs/1.3.5/glockenhof.png)

This courtyard is [seven lines of TheoScript](examples/script/court.ths), built from Theo's own catalog and rendered by Theo.

## Install

### Download

Get `theo3d-<version>-windows-x64.zip` for Windows 10 and 11 from the [latest release](https://github.com/Khazm0r/theo3d/releases/latest). You do not need Rust or a compiler. `<version>` stands for the number in the file name.

Right-click the ZIP and choose **Extract All**. Open the inner folder that contains `theo.exe`, right-click an empty spot, choose **Open in Terminal** and run:

```powershell
.\theo.exe info --check
```

The file is not signed, so Windows warns about it. In the SmartScreen window choose **More info**, then **Run anyway**.

To check a download, compare its SHA256 with `SHA256SUMS.txt` from the same release. Use `Get-FileHash FILE` in PowerShell.

Below, `theo` means `.\theo.exe` in this folder. The folder also contains the examples and the instructions for Codex and Claude.

### Build from source

You need Rust 1.85 or newer with Cargo and a native linker. On Windows these are the C++ build tools with a Windows SDK. The first build downloads the libraries listed in `Cargo.lock`.

```sh
git clone https://github.com/Khazm0r/theo3d
cd theo3d
cargo install --locked --path .
theo info --check
```

The self-test writes no files and should report `"ok":true`. To run Theo without installing it, use `cargo build --release --locked` and call `target/release/theo`, on Windows `.\target\release\theo.exe`.

**Working with Codex or Claude?** Open this folder in your agent. It finds its instructions in [AGENTS.md](AGENTS.md) and can check Theo, and build it in a source checkout, with `python tools/theo.py doctor -o calibration`.

## TheoScript

TheoScript is the language for places: courtyards, halls, forests, streets. A script is a plain `.ths` file with one instruction per line. Lengths are metres, Z points up.

### A place in seven lines

```text
world Glockenhof seed=1907
biome ancient_forest autumn
landmark fallen_bell scale=12
settlement gothic_ruins density=.7
river mountain width=4 waterfalls=3
decorate moss roots leaves debris
lighting golden_morning
```

Check it, look at it, then export it. Choose a new output folder for each run.

```sh
theo script examples/script/court.ths --check --draft
theo script examples/script/court.ths -o look --review --brief --device auto
theo script examples/script/court.ths -o game --godot-only
```

The second command renders two views, `look/world.png` and `look/angle.png`, and a short report. The third writes `world.tscn`, `world.gd` and `library.glb`. Copy that folder into a Godot 4 project and place `world.tscn` in your scene. Without `--godot-only` you get `world.glb` for other programs.

### A village in one line

![A village with fields between a castle ruin on a hill and the sea](docs/1.5.0/village.png)

```text
world Coast seed=7
landscape 1000,1000 kind=coast height=24 ground=meadow
hill -318,-256 height=18 top=125,145 slope=.3
village Aubach houses=40 at=-60,-120
dungeon Crypt style=stone rooms=12 at=-325,-300
marks start enemies=30 camps=4 treasures=8 routes=6
```

`village` lays streets, furnished houses, a market, a church, gardens and fields. `town` builds a larger place with a wall, `barrier` and `ruin=` make a castle ruin, and `marks` finds reachable places for enemies and treasures. The answer says what was built and names the reason for everything that found no room. [Every word with its options](docs/areas.md)

### Your own shapes

The catalog is a starting point. Define your own models and place them as often as you like.

```text
world Yard seed=4
camera 6,-9,3 0,0,1
mat Stone b9ab94 rough=.85 detail=stone
mat Wood 7a5436 rough=.7
model Table
  box Wood 0,0,.76 1.6,.8,.06
  box Wood -.7,0,.365 .08,.7,.73
  box Wood .7,0,.365 .08,.7,.73
end
model Floor
  paving Stone 8 8 1,1,.2 at=-4,-4,0
end
put Floor 0,0
row Table 3 -2.5,1 2.5,0
put lamp 3,3
lighting golden_morning
```

There is no need to calculate coordinates. `put Jug on=Table` puts a jug on the table, `put Crate right=Crate gap=.1` a crate beside another one. `grid`, `ring` and `repeat` place many copies. [How it works](docs/theoscript.md#beside-another-copy) · [Market example](examples/script/market.ths)

### Large spaces in one line

`hall`, `cave`, `canyon` and `landscape` build a whole space in the size you name. Everything else has a default, and you add your own models to it.

```text
world Hall seed=1907
hall 24,60,18 columns=8 windows=tall
lighting golden_morning shaft=false
```

<img src="docs/atelier/spaces.png" alt="A columned hall, a cave, a canyon and a valley, each built from one line" width="800">

One word changes the character: `hall 14,34,10 style=castle`, also `temple`, `industrial`, `timber`, `elven`, `dwarven`, `desert`, `station`, `nordic` or `underworld`. Caves and canyons come in ice, lava, moss, sandstone, limestone, red desert rock (`dune`), crystal and dark `abyss`.

<img src="docs/1.3.7/halls.png" alt="Ten halls from castle to underworld, a crystal cave and a red canyon, each built from one line" width="800">

[All settings](docs/areas.md#large-spaces-in-one-line)

### Houses with furniture

`building` joins rooms to a house. Doorways, stairs, facades and roofs come by themselves, in all eleven styles. `furnish=auto` puts fitting furniture into every room and keeps the ways free.

```text
world Lodge seed=4
landscape 160,150 relief=6 ground=meadow
building Inn style=timber furnish=auto
  room Taproom 9,11,3.6 furnish=tavern
  room Kitchen 6,7,3 right=Taproom
  room Attic 7,8,2.8 above=Taproom furnish=bedroom
end
lake 26,18 at=-26,-18
path -4,-60 to=Inn
lighting golden_morning shaft=false
```

<img src="docs/1.4.0/lakeside.png" alt="A nordic smithy, a timber inn and a stone cottage behind a lake, joined by paths" width="800">

The picture shows [three such houses](examples/script/lakeside.ths). The export for Godot brings lamps that shine, moving water and grass in the wind. [Rooms](docs/areas.md#rooms-that-belong-together) · [Furniture](docs/areas.md#furnish-a-room) · [Landscape](docs/areas.md#buildings-in-a-landscape) · [Water](docs/areas.md#water-in-one-line) · [Your own style](docs/areas.md#your-own-style)

### Get the size right

A picture has no scale, so a hall easily ends up as a small room. Write down the size you want and Theo measures what was built.

```text
plan room 24,60,18 eye=1.7 layers=12,30
gauge Door door
```

This asks for a hall 24 m wide, 60 m deep and 18 m high, seen from 1.7 m, with a door of ordinary height. `plan area 40,40` does the same for open land. Theo reports what is too small, too large or empty, and a review adds a floor plan and a view with figures of 1.8 m. They appear only in these check pictures.

| Main view with figures | Floor plan in metres, planned in orange, built in blue |
| --- | --- |
| <img src="docs/1.3.6/court-scale.png" alt="The courtyard with two orange figures marked 20 and 31 metres away" width="480"> | <img src="docs/1.3.6/court-plan.png" alt="The courtyard from above with a five metre grid, the planned square and the slightly smaller built area" width="300"> |

Theo compares the scene with your plan. Whether the plan suits your concept picture remains your decision or that of your agent.

### More

| Task | Where to look |
| --- | --- |
| Learn all commands | [TheoScript guide](docs/theoscript.md) or `theo spec script` |
| Choose ready-made pieces for areas | [Catalog and quality checks](docs/areas.md) or `theo spec areas` |
| Collect your own models and share selected ones | [Model libraries (German)](docs/library.md) |
| Place animated figures and play them in Godot | [Figures from Anima](docs/theoscript.md#figures-from-anima) |
| Compare the result with a concept picture | [Concept check](docs/concept.md) |
| Find floating parts and gaps | [Hints](docs/theoscript.md#hints) |
| Check rooms, doors, holes and light, walk through in Godot | [Check a finished area](docs/check.md) |
| Water, roots, surfaces and light | [Natural scenes](docs/nature.md) |
| Build sails, cloth, ropes, snow, fur and mountains, measure a concept picture | [Techniques](docs/techniques.md) |
| Start from a finished example | [Example scripts](examples/script) |

## Single models

For one object there is a compact language and a JSON format. Both check the geometry while they build it.

```sh
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb
```

The first command drills a hole through a block and prints `1`, the number of holes. The others render a wheel from above and export a pair of gears. `theo spec` explains the language.

Theo can also simplify a model into detail levels, generate buildings and plants from recipes and place many copies of shared models.

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 --distances 8,25 --godot -o cart
theo generate examples/generate/house.json -o house --preview
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats
```

| Result | More |
| --- | --- |
| `cart` holds a handcart with 7,524, 5,000 and 2,000 triangles | [Detail levels and collision](docs/game.md) · [Textures](docs/surfaces.md) |
| `house` holds an editable model with its materials | [Buildings, plants and terrain](docs/generate.md) |
| `village` holds a scene with 779 placed models | [Scenes](docs/world.md) |

[The tour](docs/tour.md) continues with sculpting, a watermill, light through water, GPU rendering and automatic correction.

![A wooden watermill in an autumn forest with light between the trees](docs/atelier/brook.png)

## Good to know

* Theo builds static geometry and renders single images. It has no graphical scene editor, rigging or fluid simulation and does not read Blender projects.
* Each closed shape is checked on its own. Whether parts fit together, a door is passable or an object can be manufactured needs a separate look.
* `--device auto` uses the GPU when possible and names the reason when it falls back to the CPU. [GPU rendering](docs/gpu.md)
* Exports are GLB, glTF, OBJ and binary STL. [All commands, exit codes and limits](docs/cli.md)

## Documentation

* **Agents:** [instructions](AGENTS.md) · [modelling skill](skills/theo/SKILL.md) · [optional MCP adapter](tools/mcp/README.md) · [comparing two computers (German)](docs/abgleich.md)
* **Versions:** [changelog](CHANGELOG.md) · [patch notes 1.5.0 (German)](docs/patchnotes-1.5.0.md)
* **Background:** [measurements and limits](docs/results.md) · [compact GLB files](docs/meshopt.md) · [project history](docs/roadmap.md)

To work on Theo itself, run `cargo test --workspace --locked` and read [Contributing](CONTRIBUTING.md). Maintainers find the release steps in [docs/release.md](docs/release.md).

Theo3D is available under the [MIT license](LICENSE). Dependencies keep their [own licenses](docs/abhaengigkeiten.md).
