"""End-to-end check of the optional local TheoScript tools. Python 3.10+."""
import argparse
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
ADAPTER = ROOT / "tools/mcp/theo_mcp.py"
INIT = dict(protocolVersion="2025-11-25", capabilities={}, clientInfo={"name": "areas", "version": "1"})
SOURCE = ("world Tor seed=7\ncamera 0,-4,1 0,0,1 fov=35\nstudio {\"size\":[128,72],\"samples\":1}\n"
          "model Stufe at=0,0,0 bake=auto atlas=64\n box Stone 0,0,.1 1,1,.2\nend")
CHECK = "theo_script"
EXPORT = "theo_script_export"


def run(exe, work, options, calls):
    def packet(i, method, **params):
        record = {"jsonrpc": "2.0", "method": method, "params": params}
        if i is not None:
            record["id"] = i
        return json.dumps(record).encode() + b"\n"
    buf = (packet(0, "initialize", **INIT) + packet(None, "notifications/initialized")
           + packet(1, "tools/list"))
    for i, (name, args) in enumerate(calls):
        buf += packet(i + 2, "tools/call", name=name, arguments=args)
    proc = sp.run([sys.executable, "-I", "-B", ADAPTER, "--theo", exe, *options], cwd=work,
                  input=buf, capture_output=True, timeout=100)
    assert proc.returncode == 0 and not proc.stderr, proc.stderr
    rows = [json.loads(s) for s in proc.stdout.splitlines()]
    assert [r["id"] for r in rows] == list(range(len(calls) + 2))
    names = {t["name"] for t in rows[1]["result"]["tools"]}
    return names, rows[2:]


def value(row, failed=False):
    data = row["result"]
    assert data["isError"] is failed, row
    return json.loads(data["content"][0]["text"])


def test(exe):
    with tempfile.TemporaryDirectory(prefix="Theo Bach ü ") as tmp:
        folder = Path(tmp)
        names, records = run(exe, tmp, ["--script"], [
            ("theo_script_help", {"topic": "nature"}),
            (CHECK, dict(source=SOURCE, draft=True)),
            (CHECK, dict(revision=1, replace=["Stufe", "Bank"])),
            (CHECK, dict(revision=2, append="move Bank 1 1,0,0")),
            (CHECK, dict(revision=3, append="INVALID")),
            (CHECK, dict(revision=3, replace=["0", "4"])),
            (CHECK, dict(revision=2, append="move Bank 1 1,0,0")),
            (CHECK, dict(revision=3, file="../outside")),
            (CHECK, dict(revision=True)),
            (CHECK, dict(revision=3)),
            (CHECK, dict(source="x" * (768 * 1024 + 1))),
            (EXPORT, dict(revision=3, mode="meshopt")),
        ])
        assert names == {"theo_correct", CHECK, "theo_script_help", "theo_script_read"}
        assert "around=auto" in records[0]["result"]["content"][0]["text"]
        assert value(records[1])["draft"] and [value(records[i])["revision"] for i in [1, 2, 3, 9]] == [1, 2, 3, 3]
        assert value(records[4], True)["line"] == 8
        for i in [4, 5, 6, 7, 8, 10]:
            assert value(records[i], True)["retained"] == 3
        assert records[11]["error"]["code"] == -32602
        assert not list(folder.iterdir())
        initial = folder / "Anfang.ths"
        original = b"\xef\xbb\xbf" + SOURCE.replace("\n","\r\n").encode()
        initial.write_bytes(original)
        read = "theo_script_read"
        names, records = run(exe, tmp, ["--start-area", initial], [
            (read, dict(find="model Stufe", count=2)),
            (read, dict(start=5, count=32)),
            (read, dict(start=0)),
            (read, dict(start=True)),
            (read, dict(file="../other.ths")),
            (read, dict(find="not_here")),
            (read, dict(count=33)),
            (CHECK, dict(revision=1, replace=["model Stufe", "model Bank"])),
            (read, dict(find="model Bank",count=1)),
            (read, dict(start=6,find="model Bank")),
            (read, dict(find="",count=3)),
        ])
        assert EXPORT not in names and read in names
        assert value(records[0]) == dict(start=4,end=5,total=6,revision=1,text="\n".join(SOURCE.splitlines()[3:5]))
        assert value(records[1])["end"] == 6
        for i in [2,3,4,5,6,9,10]:
            assert value(records[i],True)["err"]
        assert value(records[7])["revision"] == value(records[8])["revision"] == 2
        assert value(records[8])["text"].startswith("model Bank ")
        assert list(folder.iterdir()) == [initial] and initial.read_bytes() == original
        modes = ["glb", "meshopt", "godot", "preview", "review", "stage"]
        names, records = run(exe, tmp, ["--areas", tmp], [
            (CHECK, dict(source=SOURCE, draft=True)),
            (EXPORT, dict(revision=1, mode="glb", out="outside")),
            (EXPORT, dict(revision=1, mode="../outside")),
            (EXPORT, dict(revision=0, mode="meshopt")),
            *((EXPORT, dict(revision=1, mode=m)) for m in modes),
            ("theo_script_help", {"topic": "areas"}),
        ])
        assert EXPORT in names
        for i in [1, 2, 3]:
            assert value(records[i], True)["retained"] == 1
        exports = {m: folder / value(records[i + 4])["output"] for i, m in enumerate(modes)}
        assert set(folder.iterdir()) == set(exports.values()) | {initial} and len(set(exports.values())) == len(modes)
        assert {f.name for f in exports["godot"].iterdir()} == {"world.gd", "world.tscn", "library.glb"}
        assert "fallen_bell" in records[-1]["result"]["content"][0]["text"]
        assert {f.name for f in exports["review"].iterdir()} == {"world.png", "angle.png", "review.json"}
        review = json.loads((exports["review"] / "review.json").read_bytes())
        assert not review["draft"] and len(review["views"]) == 2 and "coarse_geometry" in review["issues"]
        assert "TheoCamera" in (exports["stage"] / "world.tscn").read_text(encoding="utf-8")
        assert (exports["preview"] / "world.png").read_bytes().startswith(b"\x89PNG")
        assert (exports["meshopt"] / "source.ths").read_text(encoding="utf-8").strip() == SOURCE
        packed = exports["meshopt"] / "world.glb"
        assert b"EXT_meshopt_compression" in packed.read_bytes()
        restored = folder / "roundtrip.glb"
        sp.run([exe, "meshopt", packed, "--decode", "-o", restored], check=True, capture_output=True)
        assert restored.read_bytes() == (exports["glb"] / "world.glb").read_bytes()
        disk_calls = len(records)
        pack = folder / "test.thlib"
        pack.write_text("theolib 1\nmodel Panel\nparam side 1\nbox Gold 0,0,0 $side,1,.2\nend\n",
                        encoding="utf-8")
        mounted = "world Stage\nuse kit:Panel p.side=2 at=0,0,0\ncamera 0,-4,2 0,0,0\nstudio {\"size\":[80,64],\"samples\":1}"
        lookup = "theo_library_list"
        names, records = run(exe, tmp, ["--areas", tmp, "--library", "kit=" + str(pack)], [
            (lookup, {"find": "pan", "details": True}),
            (lookup, {"path": "../other.thlib"}),
            (CHECK, dict(source=mounted)),
            (CHECK, dict(source=mounted, library="other.thlib")),
            (EXPORT, dict(revision=1, mode="review", brief=True, focus="Panel")),
            (EXPORT, dict(revision=1, mode="split")),
            (EXPORT, dict(revision=1, mode="glb", brief=True)),
            ("theo_script_help", {"topic": "library"}),
        ])
        assert lookup in names
        model = value(records[0])["models"][0]
        assert model["name"] == "kit:Panel" and model["params"]["side"] == "1"
        for i in [1, 3, 6]:
            assert value(records[i], True)["err"] == "arguments"
        assert value(records[2])["revision"] == 1
        check = value(records[4])
        assert check["review"]["coarse"]["Panel"] == 12
        assert (folder / check["output"] / "review.short.json").is_file()
        split = folder / value(records[5])["output"]
        assert {f.name for f in split.iterdir()} == {"models.thlib", "scene.ths"}
        assert "param side 2" in (split / "models.thlib").read_text(encoding="utf-8")
        assert "library save" in records[7]["result"]["content"][0]["text"]
        return dict(memory_calls=12, read_and_edit_calls=11, disk_calls=disk_calls,
                    library_calls=len(records), modes=modes, roundtrip=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    print(json.dumps(test(parser.parse_args().exe.resolve())))
