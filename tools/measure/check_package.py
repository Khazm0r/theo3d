"""Unpack a finished download and use it like someone without Rust. Standard library only."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--arch", action="append", default=[], help="Also run this part of a universal macOS file")
    args = parser.parse_args()
    windows = os.name == "nt"
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO", "RUST"))}
    env["PATH"] = str(Path(os.environ["SystemRoot"]) / "System32") if windows else "/usr/bin:/bin"
    env["PYTHONUTF8"] = "1"  # The folder name below is not plain ASCII.
    assert not shutil.which("cargo", path=env["PATH"])

    def run(*cmd, data=b""):
        proc = subprocess.run([str(c) for c in cmd], input=data, cwd=root, env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=900)
        assert proc.returncode == 0, (cmd, proc.returncode, proc.stdout[-1500:], proc.stderr[-1500:])
        return proc.stdout.decode("utf-8")

    with tempfile.TemporaryDirectory(prefix="Theo Prüfung ") as name:
        base = Path(name).resolve()
        if args.archive.suffix == ".zip":
            with zipfile.ZipFile(args.archive) as z:
                z.extractall(base)
        else:
            with tarfile.open(args.archive) as t:
                t.extractall(base, filter="data")
        [root] = base.iterdir()
        assert args.archive.name.startswith(root.name + "."), root.name
        record = json.loads((root / "theo-package.json").read_text(encoding="utf-8"))
        exe = root / record["exe"]
        body = exe.read_bytes()
        assert not (root / "Cargo.toml").exists()
        # The static runtime must not ask for the Visual C++ redistributable.
        assert not windows or b"vcruntime" not in body.lower()
        for page in root.rglob("*.md"):
            for link in re.findall(r"\]\(([^)\s]+)\)", page.read_text(encoding="utf-8")):
                path = link.partition("#")[0]
                assert not path or re.match(r"[a-z]+:", path) or (page.parent / path).exists(), (page.name, link)

        assert run(exe, "--version").split()[-1] == record["theo"]
        starts = [[exe], *(["/usr/bin/arch", "-" + a, exe] for a in args.arch)]
        for i, start in enumerate(starts):
            info = json.loads(run(*start, "info", "--check"))
            assert info["check"]["ok"] and info["gpu_build"]
            assert (info["theo"], info["source_id"]) == (record["theo"], record["source_id"])
            small = "world Yard seed=4\nmat Wood 7a5436\nmodel Post\nbox Wood 0,0,.5 .2,.2,1\nend\nrow Post 3 0,0 2,0\n"
            (root / "post.ths").write_text(small, encoding="utf-8")
            assert json.loads(run(*start, "script", "post.ths", "-o", f"post{i}"))["instances"] == 3
            assert (root / f"post{i}/world.glb").read_bytes()[:4] == b"glTF"
            court = "examples/script/court.ths"
            assert json.loads(run(*start, "script", court, "--check", "--draft"))["area"] == "Glockenhof"
            run(*start, "script", court, "-o", f"game{i}", "--godot-only")
            assert sorted(p.name for p in (root / f"game{i}").iterdir()) == ["library.glb", "world.gd", "world.tscn"]

        launcher = [sys.executable, "-B", root / "tools/theo.py"]
        assert Path(run(*launcher, "path").strip()) == exe
        assert json.loads(run(*launcher, "info"))["source_id"] == record["source_id"]
        doctor = json.loads(run(*launcher, "doctor", "-o", "calibration"))
        assert doctor["ok"] and (root / "calibration/views/world.png").is_file()
        hello = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}}}
        reply = json.loads(run(sys.executable, "-I", "-B", root / "tools/mcp/theo_mcp.py", "--theo", exe,
                               data=json.dumps(hello).encode() + b"\n").splitlines()[0])
        assert reply["result"]["serverInfo"]
    print(json.dumps({"ok": True, "package": args.archive.name, "source_id": record["source_id"], "runs": len(starts)}))


if __name__ == "__main__":
    main()
