"""Check the fern example, editor export, normal transfer and native previews offline."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from read_png import read

ROOT = Path(__file__).resolve().parents[2]
MODEL = ROOT / "examples/sculpt"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theo", type=Path)
    parser.add_argument("--hardware", action="store_true", help="also compare native Vulkan normals")
    args = parser.parse_args()
    exe = args.theo.resolve()

    with tempfile.TemporaryDirectory(prefix="theo_sculpt_") as name:
        work = Path(name)

        def job(*cmd):
            result = subprocess.run([exe, *cmd], cwd=work, capture_output=True, timeout=180)
            assert result.returncode == 0, (cmd, result.stdout[:512], result.stderr[:512])
            return json.loads(result.stdout)

        low = MODEL / "fern.json"
        high = MODEL / "fern-high.json"
        look = json.loads((MODEL / "fern-look.json").read_bytes())
        look.update(size=[264, 216], samples=1, **{"pass": "normal"})
        (work / "look.json").write_text(json.dumps(look), encoding="utf-8")
        editor = job("sculpt", "-f", high, "-o", "studio.html")
        assert editor["strokes"] == 79 and editor["triangles"] == 81920
        html = (work / "studio.html").read_text(encoding="utf-8")
        data = json.loads(html.split('id="source">', 1)[1].split("</script>", 1)[0])
        assert data["base"] == json.loads(low.read_bytes())
        assert data["strokes"] == json.loads(high.read_bytes())["parts"][0]["sculpt"]["strokes"]

        def normals(path):
            pixels = read(path)
            assert pixels.bpp == 4 and pixels.bits == 8 and not pixels.srgb
            return pixels.data

        for source, output in [(low, "plain.png"), (high, "high.png")]:
            job("-f", source, "--look", "look.json", "--stats", "-o", output)
        base, detailed = normals(work / "plain.png"), normals(work / "high.png")
        common = ["game", "-f", low, "--look", "look.json", "--high", high,
                  "--bake-normals", "--atlas", "1024", "--padding", "4", "--cage", "0.13",
                  "--max-miss", "0", "--preview", "--lod", "640,320", "--distances", "4,10"]
        cpu = job(*common, "--device", "cpu", "-o", "cpu")
        assert [x["triangles"] for x in cpu["levels"]] == [1280, 640, 320]
        report = {"strokes": editor["strokes"], "levels": []}
        for level in cpu["levels"]:
            m = level["normal_map"]
            assert m["missed"] == 0 and m["hits"] == m["tested"] > 10000
            assert m["source_triangles"] == 81920 and m["green"] == "+Y"
            encoded = (work / "cpu" / m["file"]).read_bytes()
            assert encoded in (work / "cpu" / level["file"]).read_bytes()
            report["levels"].append({"triangles": level["triangles"], "hits": m["hits"]})

        normal = read(work / "cpu/lod0-normal.png")
        assert normal.bpp == 3 and not normal.srgb and normal.bits == 8
        assert min(normal.data[2::3]) >= 128
        mapped = normals(work / "cpu/lod0.png")
        assert mapped[3::4] == base[3::4], "baking changed the silhouette"
        # Compare world normals in the face of the relief, away from the contour.
        channels = [4 * (y*264 + x) + k for y in range(50, 165) for x in range(80, 184) for k in range(3)]

        def mae(a, b):
            return round(sum(abs(a[i] - b[i]) for i in channels) / len(channels), 5)

        report["original_error"] = mae(base, detailed)
        report["baked_error"] = mae(mapped, detailed)
        assert report["baked_error"] < report["original_error"], report
        if args.hardware:
            gpu = job(*common, "--device", "gpu", "-o", "gpu")
            for level in gpu["levels"]:
                f = level["file"]
                assert (work / "cpu" / f).read_bytes() == (work / "gpu" / f).read_bytes()
                assert level["renderer"]["device"] == "gpu"
            report["gpu_error"] = mae(mapped, normals(work / "gpu/lod0.png"))
            assert report["gpu_error"] < 0.5, report
            report["adapter"] = gpu["levels"][0]["renderer"]["adapter"]
        print(json.dumps(report, sort_keys=True))


if __name__ == "__main__":
    main()
