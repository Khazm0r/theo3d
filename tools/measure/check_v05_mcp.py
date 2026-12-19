"""Exercise the actual stdio adapter and compare responses with an independent CLI call."""
import argparse
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
ADAPTER = ROOT / "tools/mcp/theo_mcp.py"
INIT = dict(protocolVersion="2025-11-25", capabilities={}, clientInfo={"name": "local-check", "version": "1"})
JOB = dict(v=1, model="v3;breite=7mm;b(breite,2mm,5mm) # Übung",
           edit={"breite": [1, 25, 1]}, goals=[{"metric": "size.x", "target": .013, "tol": 1e-10}])


def packet(rid, method, **params):
    m = {"jsonrpc": "2.0", "method": method, "params": params}
    if rid is not None:
        m["id"] = rid
    return json.dumps(m, ensure_ascii=False, separators=(",", ":")).encode() + b"\n"


def invoke(rid, job, **options):
    return packet(rid, "tools/call", name="theo_correct", arguments={"job": job, **options})


def payload(record):
    return json.loads(record["result"]["content"][0]["text"])


def test(exe):
    messages = [
        packet(0, "tools/list"),
        packet(1, "initialize", **INIT),
        packet(2, "tools/list"),
        packet(None, "notifications/initialized"),
        packet("3", "ping"),
        packet(4, "tools/list"),
        invoke(5, JOB, check=True),
        invoke(6, JOB, trace=True),
        invoke(7, dict(JOB, model="v3;breite=13mm;b(breite)")),
        invoke(8, dict(JOB, file="broken.theo")),
        invoke(9, JOB, args=["--output", "unexpected.glb"]),
        invoke(10, JOB, trace="yes"),
        invoke(11, dict(JOB, budget={"ms": 60001})),
        packet(12, "tools/call", name="arbitrary", arguments={}),
        packet(13, "files/list"),
        packet(None, "notifications/unrecognized"),
        packet(14, "initialize", **INIT),
        invoke(15, dict(JOB, model="; not a model | arbitrary", edit={})),
        invoke(16, dict(JOB, model="v3;b(1)", edit={}, goals=[{"metric": "size.x", "target": 1e5}])),
        invoke(17, dict(JOB, model="x" * (768 * 1024))),
        packet(18, "ping"),
    ]
    broken = [b"{\n", b'{"a":1,"a":2}\n', b'\xff\n', b'["\\ud800"]\n',
              b'[NaN]\n', b"[1e-9999]\n", b'['*2000+b']'*2000+b'\n', b' '*5300000+b'\n']
    with tempfile.TemporaryDirectory(prefix="Theo ü ") as tmp:
        proc = sp.run([sys.executable, "-I", "-B", ADAPTER, "--theo", exe], cwd=tmp,
                      input=b"".join(messages[:-1] + broken + messages[-1:]), capture_output=True, timeout=60)
        assert not any(Path(tmp).iterdir())
    assert proc.returncode == 0 and not proc.stderr, proc.stderr
    rows = [json.loads(s) for s in proc.stdout.splitlines()]
    assert len(rows) == 19 + len(broken)
    assert all(r["jsonrpc"] == "2.0" for r in rows)
    assert [r["id"] for r in rows[:18]] == [0, 1, 2, "3", *range(4, 18)]
    assert rows[-1]["id"] == 18 and rows[-1]["result"] == {}
    assert [r["error"]["code"] for r in rows[18:-1]] == [-32700] * 7 + [-32600], rows[18:-1]
    assert rows[0]["error"]["code"] == rows[2]["error"]["code"] == -32002
    assert rows[1]["result"]["protocolVersion"] == INIT["protocolVersion"]
    assert rows[3]["result"] == {}
    spec, = rows[4]["result"]["tools"]
    assert spec["name"] == "theo_correct" and list(spec["inputSchema"]["properties"]) == ["job", "check", "trace"]
    assert payload(rows[5])["stop"] == "paused" and payload(rows[5])["source"] == JOB["model"]
    reference = sp.check_output([exe, "agent", "-", "--source", "--trace"], input=json.dumps(JOB).encode())
    assert reference.rstrip() == rows[6]["result"]["content"][0]["text"].encode()
    assert payload(rows[6])["values"] == {"breite": 13} and payload(rows[7])["best"] == 0
    assert all(rows[i]["result"]["isError"] for i in [8, 9, 10, 11, 17])
    assert [payload(rows[i])["err"] for i in [8, 9, 10, 11, 17]] == [
        "job", "arguments", "arguments", "budget", "job_size"]
    assert [rows[i]["error"]["code"] for i in [12, 13, 14]] == [-32602, -32601, -32600]
    assert payload(rows[15])["valid"] is False
    assert payload(rows[16])["stop"] == "locked"
    assert all(not rows[i]["result"]["isError"] for i in [5, 6, 7, 15, 16])
    return dict(protocol=INIT["protocolVersion"], requests=len(rows), notifications=2, cli_equal=True,
                rejected_frames=len(broken), files_written=0, descriptor=spec)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("-o", type=Path)
    a = p.parse_args()
    result = test(a.exe.resolve())
    if a.o:
        a.o.write_bytes((json.dumps(result, indent=2) + "\n").encode())
    print({k: v for k, v in result.items() if k != "descriptor"})
