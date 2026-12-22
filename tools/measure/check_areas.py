"""Exercise calibration, cross-machine diagnostics, catalog and bounded batches with a native binary."""
from contextlib import redirect_stdout
from copy import deepcopy
from io import StringIO
import json
import os
from pathlib import Path
import runpy
import subprocess as sp
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
START = ROOT / "tools/theo.py"
API = runpy.run_path(str(START))
READ = API["report"]
SCRIPT = ROOT / "examples/script"


def check_reports(tmp, exe):
    cal = tmp / "fresh copy"
    assert API["doctor"](exe, ["-o", str(cal)]) == 0
    reference = READ(cal)
    other = READ(cal / "views")
    compare = API["comparison"]
    assert compare(reference, other)["ok"]
    assert compare(other, reference)["model_payload_matches"]
    assert API["source_id"]() == reference["source_id"]
    # The sculpt interface is embedded in the binary too.
    names = set(list(API["inputs"]())[::2])
    assert b"src/sculpt/brush.js\0" in names and b"src/sculpt/index.html\0" in names
    assert reference["quality"] == "hero"
    assert reference["surfaces"]["normal_models"] > 0
    for key in ("source_id", "script_id", "geometry_id", "placement_id", "shading_id", "studio_id",
                "quality", "seed", "draft", "issues", "surfaces", "triangles"):
        k = "counts" if key == "triangles" else key
        pair = compare(reference, {**other, key: "changed"})
        assert not pair["ok"] and pair["differences"] == [k], (k, pair)
        assert pair["model_payload_matches"] == (k not in ("geometry_id", "placement_id", "shading_id"))
    grid = deepcopy(other)
    grid["views"][1]["metrics"]["rgb_grid"] = [[255, 255, 255]] * 48
    assert compare(reference, grid)["differences"] == ["image_2"]
    trial = json.loads((cal / "doctor.json").read_text(encoding="utf-8"))
    trial.update(ok=False, issues=["godot"])
    trial["library"]["normals"] -= 1
    bad = tmp / "failure.json"
    bad.write_text(json.dumps(trial), encoding="utf-8-sig")
    pair = compare(reference, READ(bad))
    assert not pair["ok"] and pair["differences"] == ["calibration", "library"]
    assert pair["model_payload_matches"]
    for path, rc in ((cal / "views", 0), (bad, 4)):
        cmd = [sys.executable, "-I", "-B", START, "compare", cal, path]
        run = sp.run(cmd, capture_output=True, timeout=30)
        assert run.returncode == rc and json.loads(run.stdout)["ok"] == (rc == 0), run
    try:
        API["doctor"](exe, ["-o", str(cal)])
    except FileExistsError:
        pass
    else:
        raise AssertionError("overwrote a previous diagnostic")


def check_catalog(tmp, exe):
    src = SCRIPT / "court.ths"
    assert len(src.read_text(encoding="utf-8").splitlines()) == 7
    plain = tmp / "unpacked.ths"
    plain.write_bytes(sp.check_output([exe, "script", src, "--unpack"], timeout=60))
    assert plain.stat().st_size > src.stat().st_size * 10
    for name in (src, plain):
        dest = tmp / name.stem
        res = API["invoke"](exe, "script", name, "-o", dest, "--godot-only", "--stats")
        assert res["models"] > 20 and res["instances"] > 400 and res["triangles"] > 1000000, res
        assert res["colliders"] > 0
    for name in ("library.glb", "world.tscn", "world.gd"):
        assert (tmp / src.stem / name).read_bytes() == (tmp / plain.stem / name).read_bytes(), name
    # A full build also has to work with the alternate foliage, season and settlement.
    result = API["invoke"](exe, "script", SCRIPT / "pass.ths", "--check", "--stats")
    assert result["quality"] == "standard" and result["triangles"] > 100000
    stage = tmp / "bell"
    API["invoke"](exe, "script", SCRIPT / "study.ths", "-o", stage, "--review", "--focus", "Bell",
                  "--device", "cpu")
    check = READ(stage)
    assert check["focus"] == "Bell" and check["views"][1]["visibility"]["focus_coverage"] > .05
    assert not list(stage.glob("*.glb"))


def check_batch(tmp, exe):
    os.environ["THEO_JOBS"] = "4"
    out = tmp / "queue"
    bad = tmp / "invalid.ths"
    bad.write_text("world Error\nprefab X unsupported at=0,0,0\n", encoding="utf-8")
    items = [SCRIPT / "allee.ths", bad, SCRIPT / "study.ths"]
    dest = ["-o", str(out), "--draft", "--workers", "2", *map(str, items)]
    assert API["batch"](exe, dest) == 4
    meta = json.loads((out / "batch.json").read_text(encoding="utf-8"))
    assert [r["source"] for r in meta["results"]] == [p.name for p in items]
    assert [r["ok"] for r in meta["results"]] == [True, False, True]
    assert [meta[k] for k in ("workers", "jobs_per_worker", "count", "failed")] == [2, 2, 3, 1]
    run = tmp / "render"
    args = ["-o", str(run), "--mode", "review", "--device", "cpu", str(items[0])]
    with redirect_stdout(StringIO()):
        assert API["batch"](exe, args) == 0
    r = READ(run / "0001")
    meta = json.loads((run / "batch.json").read_text(encoding="utf-8"))
    assert meta["attention"] == int(bool(r["issues"]))
    pack = tmp / "props.thlib"
    sample = tmp / "compact.ths"
    pack.write_text("theolib 1\nasset Tree pine height=3\n", encoding="utf-8")
    sample.write_text("world Gate\nuse pack:Tree at=0,0,0\ncamera 0,-6,2 0,0,1.3\n"
                      "studio {\"size\":[96,72],\"samples\":1}\n", encoding="utf-8")
    dest = tmp / "short"
    args = ["-o", str(dest), "--mode", "review", "--brief", "--library", "pack=" + str(pack), str(sample)]
    with redirect_stdout(StringIO()):
        assert API["batch"](exe, args) == 0
    summary = json.loads((dest / "0001/review.short.json").read_bytes())
    assert summary["issues"] == READ(dest / "0001")["issues"]
    assert summary["triangles"]["Tree"] > 0
    assert "rgb_grid" not in json.dumps(summary)


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="theo-area-") as directory:
        folder = Path(directory)
        check_reports(folder, binary)
        check_catalog(folder, binary)
        check_batch(folder, binary)
    print("Calibration, comparison, full area export, focus and mixed batch passed.")
