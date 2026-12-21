# Theo3D for X

[Download the media kit](<https://github.com/Khazm0r/theo3d/raw/refs/heads/launch-media/launch/Theo3D-X.zip>) · [Posts in English](Posts-EN.txt) · [Beiträge auf Deutsch](Posts-DE.txt) · [Build Theo3D](https://github.com/Khazm0r/theo3d#first-model)

![An eight-spoke wheel in gold drafting lines beside the short Theo3D program wheel2 .5 .1](Theo3D-Poster.png)

## Videos

These silent H.264 clips include English captions and play at 24 fps, 1024 × 576 pixels. Both post files also include image descriptions.

| Clip | Length | What it shows |
| --- | --- | --- |
| [Modeling code](Theo3D-Code.mp4) | 15 s | An eight-spoke wheel, a 106-part handcart and the 25-task comparison |
| [GLB export](Theo3D-Export.mp4) | 13 s | How a single handcart changes the timing result |
| [Showcase](Theo3D-Showcase.mp4) | 12 s | Three original Theo3D stills edited into a short sequence |

## Measurements

![Modeling code and fixed exchange token counts](Theo3D-Tokens.png)

**Modeling code.** The [25 fixed tasks](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/benchmarks/v13-pc/tokens.json) used 498 code tokens in Theo3D 1.3.0 and 1,663 in the tested Blender 5.3.0 Python scripts. The tokenizer was `o200k_base`. Setup and export code were excluded. Counting task text, JSON with the program and a fixed success reply gives 1,522 and 2,765 tokens. All 25 output pairs passed the geometry checks. Model calls, tool discovery, retries, images and billing fall outside this test.

**One wheel.** Theo3D has a built-in wheel command. The Blender script uses primitives and a modifier. The result depends on these [specific scripts](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/tools/measure/cases.json). See the [diagram](Theo3D-Wheel.png) and the [code](Theo3D-Scripts.png).

![Median time to model and export to GLB with and without the handcart](Theo3D-Export.png)

**Timings.** A separate [Windows x64 run](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/benchmarks/v12-pc/warm.json) measured Theo3D 1.2.0 and Blender 5.3.0 with both processes already running. Medians use nine rounds after one warm-up. Excluding the cart means subtracting its duration from each round before taking the median. Rendering and startup are outside the timed interval. [Methods and limitations](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/docs/results.md).

## Gallery

[Watermill](Watermill.png) · [Tide lantern](Tide-Lantern.png) · [Astronomical clock](Astronomical-Clock.png)

The three original renders come from the [Theo3D examples](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/README.md). The launch poster is an AI-generated illustration. The wheel diagram is a schematic. The charts and motion graphics use the project's published measurements.

[Theo3D source and MIT license](https://github.com/Khazm0r/theo3d) · [Messbericht auf Deutsch](https://github.com/Khazm0r/theo3d/blob/0f6862eedbe3b39aa1ce37e6e3cb2b5639bffced/docs/ergebnisse-1.3.md)
