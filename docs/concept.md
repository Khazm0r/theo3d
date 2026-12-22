# Compare with a concept

Put the picture you are aiming for beside what was built. Theo draws one sheet and names the main differences.

```sh
theo script area.ths -o look --review --brief --concept concept.jpg --device auto
theo concept concept.jpg screenshot.png -o check.png
```

The first command adds `look/concept.png` to a normal review. The second compares any two pictures, for example a screenshot of your game. PNG, JPEG and WebP files are recognised by content, up to 64 MiB and 64 million pixels. Everything stays on your computer.

![Four fields: the concept with a waterfall, the build without it, outlines with the waterfall in orange, and a map of the light](atelier/concept-check.png)

Here the waterfall is missing and the light is too grey.

| Field | How to read it |
| --- | --- |
| `CONCEPT` and `BUILT` | The same frame. Dashed lines divide both into thirds. |
| `OUTLINES` | Orange exists only in the concept, blue only in the build. White lines agree. Two shifted copies of one shape show a wrong position or size. |
| `LIGHT` | Blue is too dark, yellow too bright. The numbers are differences on a scale from 0 to 100. |

The receipt and both review reports contain `concept`.

| Field | Meaning |
| --- | --- |
| `concept`, `built` | Averages from 0 to 100: `light`, `contrast` between dark and bright areas, `warmth` from blue (negative) to red, and strength of `color`. |
| `issues` | `darker` `brighter` `flat` `harsh` `cooler` `warmer` `pale` `colorful` describe the build. `frame` means different proportions, `regions` that single areas differ. |
| `regions` | Thirds of the picture such as `top left`. `light` is the difference there. `detail` is `missing` or `too_much`. |
| `frame` | Appears with different proportions. Theo then compares the middle of the concept. Put `size` into the `studio` line to match the frame. |

Fix camera and proportions first, then missing things, then light. The outlines only help once both pictures share a camera position.

An empty `issues` list does not mean that the pictures look alike. Theo compares light, colours and outlines and does not recognise objects. A painted concept always differs from a render, so treat the list as places to look at, not as a score. The issues do not change the status of a review.

## A picture from Godot

Theo's renderer and a game engine light a scene differently. This command starts the area in an empty Godot 4 project, takes a picture and compares it.

```sh
python tools/theo.py godot area.ths --godot PATH_TO_GODOT -o engine --concept concept.jpg
```

The new folder holds `godot.png`, `concept.png` and `godot.json`. Your own projects are not touched. Godot opens a small window for a moment and needs a graphics driver. `--renderer mobile` or `gl_compatibility` selects another renderer, `--library` works as usual. Without `--concept` you only get the picture. The light comes from the approximate setup of `--godot-stage`. For the light of your own game take a screenshot there and use `theo concept`.
