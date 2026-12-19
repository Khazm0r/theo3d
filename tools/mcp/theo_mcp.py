"""Local MCP stdio adapter for one bounded Theo agent job at a time."""
import argparse
from decimal import Decimal
import json
import math
import os
from pathlib import Path
import subprocess as sp
import sys

PROTOCOL = "2025-11-25"
MAX_LINE = 5 * 1024 * 1024
MAX_JOB = 768 * 1024
TIMEOUT = 90
NUMBER = {"type": "number"}
STRING = {"type": "string"}


def array(item, low, high):
    return {"type": "array", "items": item, "minItems": low, "maxItems": high}


def obj(fields, *required):
    return {"type": "object", "properties": fields, "required": list(required), "additionalProperties": False}


GOAL = obj({
    "metric": STRING, "part": STRING, "other": STRING,
    "target": NUMBER, "tol": NUMBER, "min": NUMBER, "max": NUMBER,
    "via": array(STRING, 0, 16), "view": STRING, "rect": array({"type": "integer"}, 4, 4)
}, "metric")
VIEW = obj({"height": NUMBER, "target": array(NUMBER, 3, 3),
            "size": array({"type": "integer", "minimum": 1, "maximum": 512}, 2, 2)}, "height")
JOB = obj({
    "v": {"type": "integer", "const": 1},
    "model": {"type": "string", "description": "Inline Theo source. Use v3 for editable numeric bindings."},
    "edit": {"type": "object", "maxProperties": 16, "additionalProperties": array(NUMBER, 3, 3)},
    "goals": array(GOAL, 1, 32),
    "views": {"type": "object", "maxProperties": 7, "additionalProperties": VIEW},
    "budget": obj({key: {"type": "integer", "minimum": 1 if key == "stall" else 0, "maximum": n}
                   for key, n in {"changes": 512, "tokens": 2000000, "ms": 60000, "stall": 512}.items()}),
    "max_tris": {"type": "integer", "minimum": 1, "maximum": 1000000},
}, "v", "model", "goals")
TOOL = {
    "name": "theo_correct",
    "description": (
        "Check or correct an inline Theo model. edit maps literal names to [low,high,step] in original units. "
        "Goals: size.x, center.x, min.x, max.x, gap.x, offset.x (also .y and .z), area, volume, genus, "
        "triangles, vertices, parts, components, cavities. Units m. Pair goals use part then other. "
        "Image metrics width, height, border, pixels and coverage use a fixed named view. "
        "Use target and optional tol, or min/max. via lists editable names, [] only monitors. "
        "Return the best valid source, open goals and optionally the trace. Check ok before using the result."
    ),
    "inputSchema": obj({"job": JOB, "check": {"type": "boolean"}, "trace": {"type": "boolean"}}, "job"),
    "annotations": {"readOnlyHint": True, "openWorldHint": False},
}


def compact(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def unique(pairs):
    out = {}
    for key, value in pairs:
        if key in out:
            raise ValueError("duplicate key")
        out[key] = value
    return out


def finite(s):
    f = float(s)
    if not math.isfinite(f) or (f == 0 and Decimal(s) != 0):
        raise ValueError("number out of range")
    return f


def decode(raw):
    # Keep nesting bounded before json.loads allocates deeply nested lists.
    # Brackets inside the model, including escaped quotes, are plain text.
    depth, string, escape = 0, False, False
    for c in raw:
        if escape:
            escape = False
        elif c == 92 and string:
            escape = True
        elif c == 34:
            string = not string
        elif not string:
            if c in (91, 123):
                depth += 1
                if depth > 64:
                    raise ValueError("nesting limit")
            elif c in (93, 125):
                depth -= 1
    value = json.loads(raw.decode("utf-8"), object_pairs_hook=unique, parse_float=finite, parse_constant=finite)
    # Reject isolated surrogate code points even when escaped on the wire.
    compact(value).encode("utf-8")
    return value


def content(text, error=False):
    return {"content": [{"type": "text", "text": text}], "isError": error}


def invoke(exe, args):
    job = args.get("job")
    if (args.keys() - {"job", "check", "trace"} or type(job) is not dict
            or type(job.get("model")) is not str
            or any(type(args.get(k, False)) is not bool for k in ("check", "trace"))):
        return content('{"err":"arguments","need":"inline job with model, optional boolean check/trace"}', True)
    budget = job.get("budget", {})
    if type(budget) is not dict or type(budget.get("ms", 0)) is not int or budget.get("ms", 0) > 60000:
        return content('{"err":"budget","max_ms":60000}', True)
    payload = compact(job).encode("utf-8")
    if len(payload) > MAX_JOB:
        return content('{"err":"job_size"}', True)
    # The executable comes solely from the local launch configuration.
    # No filenames, process arguments or shell fragments come from the job.
    cmd = [exe, "agent", "-", "--source"]
    if args.get("check"):
        cmd.append("--check")
    if args.get("trace"):
        cmd.append("--trace")
    try:
        proc = sp.run(cmd, input=payload, capture_output=True, timeout=TIMEOUT, shell=False)
        answer = decode(proc.stdout)
        if (type(answer) is not dict or answer.get("v") != 1 or proc.returncode not in (0, 2, 3, 4)
                or proc.stderr or (proc.returncode in (0, 4) and answer.get("ok") is not (proc.returncode == 0))):
            raise ValueError("unexpected Theo reply")
        # A well-formed open diagnosis is a successful use of the tool.
        return content(proc.stdout.decode("utf-8").rstrip("\r\n"), proc.returncode in (2, 3))
    except sp.TimeoutExpired:
        return content('{"err":"timeout"}', True)
    except (OSError, ValueError, RecursionError):
        return content('{"err":"process"}', True)


def error(rid, code, message):
    return {"jsonrpc": "2.0", "id": rid, "error": {"code": code, "message": message}}


class Server:
    def __init__(self, exe):
        self.exe = exe
        self.state = "start"

    def dispatch(self, msg):
        if (type(msg) is not dict or msg.get("jsonrpc") != "2.0"
                or type(msg.get("method")) is not str or "result" in msg or "error" in msg):
            return error(None, -32600, "Invalid Request")
        method = msg["method"]
        params = msg.get("params", {})
        if "id" not in msg:
            if method == "notifications/initialized" and self.state == "init" and type(params) is dict:
                self.state = "ready"
            return None
        rid = msg["id"]
        if type(rid) not in (int, str):
            return error(None, -32600, "Invalid Request")
        bad = error(rid, -32602, "Invalid parameters")
        if type(params) is not dict:
            return bad
        if method == "initialize":
            if self.state != "start":
                return error(rid, -32600, "Already initialized")
            info = params.get("clientInfo")
            if (type(params.get("protocolVersion")) is not str or type(params.get("capabilities")) is not dict
                    or type(info) is not dict or any(type(info.get(k)) is not str for k in ("name", "version"))):
                return bad
            self.state = "init"
            result = {"protocolVersion": PROTOCOL, "capabilities": {"tools": {"listChanged": False}},
                      "serverInfo": {"name": "theo-agent", "version": "0.8.0"}}
        elif method == "ping":
            result = {}
        elif self.state != "ready":
            return error(rid, -32002, "Not initialized")
        elif method == "tools/list":
            if params.keys() - {"_meta"}:
                return bad
            result = {"tools": [TOOL]}
        elif method == "tools/call":
            if (params.get("name") != TOOL["name"] or type(params.get("arguments")) is not dict
                    or params.keys() - {"_meta", "name", "arguments"}):
                return bad
            result = invoke(self.exe, params["arguments"])
        else:
            return error(rid, -32601, "Method not found")
        return {"jsonrpc": "2.0", "id": rid, "result": result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--theo", required=True, type=Path, help="Local trusted Theo executable with agent support")
    exe = parser.parse_args().theo.resolve()
    if not exe.is_file() or (os.name == "nt" and exe.suffix.lower() != ".exe"):
        parser.error("Expected an executable file")
    server = Server(exe)
    inp = sys.stdin.buffer
    while True:
        raw = inp.readline(MAX_LINE + 1)
        if not raw:
            break
        if len(raw) > MAX_LINE:
            while raw and not raw.endswith(b"\n"):
                raw = inp.readline(MAX_LINE + 1)
            reply = error(None, -32600, "Request too large")
        else:
            try:
                reply = server.dispatch(decode(raw))
            except (ValueError, RecursionError, ArithmeticError):
                reply = error(None, -32700, "Parse error")
        if reply is not None:
            sys.stdout.buffer.write(compact(reply).encode("utf-8") + b"\n")
            sys.stdout.buffer.flush()


if __name__ == "__main__":
    main()
