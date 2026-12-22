"""Local MCP stdio adapter for one bounded Theo agent job at a time."""
import argparse
from decimal import Decimal
import json
import math
import os
from pathlib import Path
import subprocess as sp
import sys
import uuid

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


# Optional area tools. Keep the original model-only contract unless the
# operator opts in. A client never supplies command-line options or paths.
HELP_TOOL = {
    "name": "theo_script_help",
    "description": "Get concise TheoScript, library, review, area, nature or compression help.",
    "inputSchema": obj({"topic": {"type": "string", "enum": ["script", "areas", "nature", "meshopt", "library", "review"]}}),
    "annotations": {"readOnlyHint": True, "openWorldHint": False},
}
LIBRARY_TOOL = {
    "name": "theo_library_list",
    "description": "Search the operator's mounted model names. Use details for parameters and local colors.",
    "inputSchema": obj({"find": {"type": "string", "maxLength": 97}, "details": {"type": "boolean"},
                        "offset": {"type": "integer", "minimum": 0, "maximum": 1024}}),
    "annotations": {"readOnlyHint": True, "openWorldHint": False},
}
READ_TOOL = {
    "name": "theo_script_read",
    "description": (
        "Read a small slice of the current in-memory TheoScript. Line numbers start at 1. "
        "find is a literal substring to locate, at or after start. Returns revision, range, total and text."
    ),
    "inputSchema": obj({"start": {"type": "integer", "minimum": 1},
                        "count": {"type": "integer", "minimum": 1, "maximum": 32},
                        "find": {"type": "string", "minLength": 1, "maxLength": 128}}),
    "annotations": {"readOnlyHint": True, "openWorldHint": False},
}
CHECK_TOOL = {
    "name": "theo_script",
    "description": (
        "Build an inline TheoScript area in memory. Start with source as UTF-8 lines. "
        "Then pass the current revision with one append or unique replace [old,new], or alone to recheck. "
        "draft skips automatic baking. Failure retains the last valid source. Use theo_script_help for syntax."
    ),
    "inputSchema": obj({
        "source": STRING, "revision": {"type": "integer", "minimum": 1},
        "append": STRING, "replace": array(STRING, 2, 2), "draft": {"type": "boolean"},
    }),
    "annotations": {"readOnlyHint": False, "destructiveHint": False, "openWorldHint": False},
}
MODES = {"glb": [], "meshopt": ["--meshopt"], "godot": ["--godot-only"], "preview": ["--preview"],
         "review": ["--review"], "stage": ["--godot-stage"], "split": []}
EXPORT_TOOL = {
    "name": "theo_script_export",
    "description": (
        "Build the current checked area in a fresh local folder. glb and meshopt include the source. "
        "godot writes three game files. stage includes inspection lighting and camera. "
        "preview adds PNGs. review checks two views without GLBs, brief adds concise diagnostics. "
        "split creates models.thlib and scene.ths. Always uses full geometry."
    ),
    "inputSchema": obj({"revision": {"type": "integer", "minimum": 1}, "mode": {"type": "string", "enum": list(MODES)},
                        "brief": {"type": "boolean"}, "focus": {"type": "string", "minLength": 1, "maxLength": 48}},
                       "revision", "mode"),
    "annotations": {"readOnlyHint": False, "destructiveHint": False, "openWorldHint": False},
}


class Areas:
    def __init__(self, exe, folder=None, device="cpu", libraries=()):
        self.libraries = tuple(libraries)
        self.exe = exe
        self.folder = folder
        self.device = device
        self.last = ""
        self.revision = 0

    def tools(self):
        return ([HELP_TOOL, READ_TOOL, CHECK_TOOL] + ([LIBRARY_TOOL] if self.libraries else [])
                + ([EXPORT_TOOL] if self.folder else []))

    def search(self, args):
        find, details, offset = args.get("find", ""), args.get("details", False), args.get("offset", 0)
        if (args.keys() - {"find", "details", "offset"} or type(find) is not str or len(find) > 97
                or type(details) is not bool or type(offset) is not int or not 0 <= offset <= 1024):
            return self.issue("arguments")
        cmd = [self.exe, "library", "list", "--find=" + find, "--offset", str(offset), "--limit", "12"]
        if details:
            cmd.append("--details")
        proc = sp.run([*cmd, "--", *self.libraries], input=b"", capture_output=True, timeout=TIMEOUT)
        if proc.returncode or proc.stderr:
            return self.issue("library")
        return content(compact(decode(proc.stdout)))

    def read(self, args):
        first, count = args.get("start", 1), args.get("count", 6)
        if (args.keys() - {"start", "count", "find"} or type(first) is not int or first < 1
                or type(count) is not int or not 1 <= count <= 32):
            return self.issue("arguments")
        if not self.revision:
            return self.issue("no_source")
        # Match the CLI's newline numbering even if comments contain Unicode
        # line separators. Searches operate on this one source, never on disk.
        lines = self.last.removesuffix("\n").split("\n")
        if first > len(lines):
            return self.issue("line_out_of_range")
        if "find" in args:
            query = args["find"]
            if type(query) is not str or not 1 <= len(query) <= 128:
                return self.issue("arguments")
            first = next((i + 1 for i in range(first - 1, len(lines)) if query in lines[i]), None)
            if first is None:
                return self.issue("no_match")
        end = min(first + count - 1, len(lines))
        text = "\n".join(lines[first-1:end])
        if len(text.encode("utf-8")) > 16384:
            return self.issue("slice_too_large")
        return content(compact(dict(revision=self.revision, start=first, end=end,
                                    total=len(lines), text=text)))

    def issue(self, reason):
        return content(compact({"err": reason, "retained": self.revision}), True)

    def call(self, name, args):
        try:
            if name == LIBRARY_TOOL["name"]:
                return self.search(args)
            if name == READ_TOOL["name"]:
                return self.read(args)
            if name == HELP_TOOL["name"]:
                topic = args.get("topic", "script")
                if args.keys() - {"topic"} or topic not in ("script", "areas", "nature", "meshopt", "library", "review"):
                    return self.issue("topic")
                proc = sp.run([self.exe, "spec", topic], input=b"", capture_output=True, timeout=TIMEOUT)
                if proc.returncode or proc.stderr:
                    return self.issue("spec")
                return content(proc.stdout.decode("utf-8").strip())
            export = name == EXPORT_TOOL["name"]
            if export or "source" not in args:
                if (type(args.get("revision")) is not int or not self.revision
                        or args["revision"] != self.revision):
                    return self.issue("use_current_revision")
            src = self.last
            cmd = [self.exe, "script", "-"]
            if export:
                mode = args.get("mode")
                if (not self.folder or args.keys() - {"mode", "revision", "focus", "brief"}
                        or type(mode) is not str or mode not in MODES):
                    return self.issue("arguments")
                # Theo stages the whole directory and will not replace an
                # existing destination. No model text enters the pathname.
                destination = self.folder / ("theo-" + uuid.uuid4().hex)
                if mode == "split":
                    cmd = [self.exe, "library", "split", "-"]
                if "brief" in args:
                    if type(args["brief"]) is not bool or mode != "review":
                        return self.issue("arguments")
                    if args["brief"]:
                        cmd.append("--brief")
                cmd += ["-o", destination, *MODES[mode]]
                if "focus" in args:
                    focus = args["focus"]
                    if mode != "review" or type(focus) is not str or not 1 <= len(focus) <= 48:
                        return self.issue("arguments")
                    cmd += ["--focus=" + focus]
                if mode in ("preview", "review"):
                    cmd += ["--device", self.device]
            else:
                edits = {"source", "append", "replace"} & args.keys()
                if (len(edits) > 1 or args.keys() - {"revision", "draft"} - edits
                        or type(args.get("draft", False)) is not bool):
                    return self.issue("arguments")
                if "source" in edits:
                    if "revision" in args or type(args["source"]) is not str:
                        return self.issue("arguments")
                    src = args["source"]
                elif "append" in edits:
                    if type(args["append"]) is not str:
                        return self.issue("arguments")
                    src += "\n" + args["append"]
                elif "replace" in edits:
                    pair = args["replace"]
                    if type(pair) is not list or len(pair) != 2 or not all(type(v) is str for v in pair):
                        return self.issue("arguments")
                    old, new = pair
                    if not old or src.find(old) == -1 or src.find(old) != src.rfind(old):
                        return self.issue("replace_needs_unique_match")
                    src = src.replace(old, new, 1)
                cmd += ["--check"]
                if args.get("draft"):
                    cmd += ["--draft"]
            cmd.extend("--library=" + item for item in self.libraries)
            payload = src.encode("utf-8")
            if len(payload) > MAX_JOB:
                return self.issue("job_size")
            proc = sp.run(cmd, input=payload, capture_output=True, timeout=TIMEOUT, shell=False)
            result = decode(proc.stdout)
            if type(result) is not dict or proc.stderr or proc.returncode not in (0, 2, 3, 4):
                return self.issue("process")
            if proc.returncode:
                result["retained"] = self.revision
                return content(compact(result), True)
            if result.get("ok") is not True:
                return self.issue("process")
            if export:
                result["output"] = destination.name
            elif src != self.last:
                self.revision += 1
                self.last = src
            result["revision"] = self.revision
            return content(compact(result))
        except sp.TimeoutExpired:
            return self.issue("timeout")
        except (OSError, ValueError, RecursionError):
            return self.issue("process")


def error(rid, code, message):
    return {"jsonrpc": "2.0", "id": rid, "error": {"code": code, "message": message}}


class Server:
    def __init__(self, exe, areas=None):
        self.exe = exe
        self.areas = areas
        self.tools = [TOOL] + (areas.tools() if areas else [])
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
                      "serverInfo": {"name": "theo-agent", "version": "1.0.0"}}
        elif method == "ping":
            result = {}
        elif self.state != "ready":
            return error(rid, -32002, "Not initialized")
        elif method == "tools/list":
            if params.keys() - {"_meta"}:
                return bad
            result = {"tools": self.tools}
        elif method == "tools/call":
            if (not any(params.get("name") == t["name"] for t in self.tools)
                    or type(params.get("arguments")) is not dict
                    or params.keys() - {"_meta", "name", "arguments"}):
                return bad
            if params["name"] == TOOL["name"]:
                result = invoke(self.exe, params["arguments"])
            else:
                result = self.areas.call(params["name"], params["arguments"])
        else:
            return error(rid, -32601, "Method not found")
        return {"jsonrpc": "2.0", "id": rid, "result": result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--theo", required=True, type=Path, help="Local trusted Theo executable with agent support")
    parser.add_argument("--script", action="store_true", help="Allow TheoScript checks and edits in memory")
    parser.add_argument("--library", action="append", default=[],
                        help="Expose an operator-selected [NAME=]FILE.thlib to TheoScript tools. Repeatable.")
    parser.add_argument("--start-area", type=Path, help="Preload this operator-selected .ths for small-context edits")
    parser.add_argument("--areas", type=Path, help="Also allow exports in this existing local directory")
    parser.add_argument("--preview-device", choices=("cpu", "auto", "gpu"), default="cpu")
    args = parser.parse_args()
    exe = args.theo.resolve()
    if not exe.is_file() or (os.name == "nt" and exe.suffix.lower() != ".exe"):
        parser.error("Expected an executable file")
    folder = args.areas.resolve() if args.areas else None
    if folder is not None and not folder.is_dir():
        parser.error("--areas needs an existing output directory")
    areas = (Areas(exe, folder, args.preview_device, args.library)
             if args.script or folder or args.start_area or args.library else None)
    if args.start_area:
        if not args.start_area.is_file() or args.start_area.suffix.lower() != ".ths":
            parser.error("--start-area expects a .ths file")
        try:
            with args.start_area.open("rb") as f:
                raw = f.read(MAX_JOB + 1)
            if len(raw) > MAX_JOB:
                parser.error("--start-area exceeds 768 KiB")
            text = raw.decode("utf-8-sig").replace("\r\n", "\n")
        except (OSError, UnicodeError) as err:
            parser.error(str(err))
        reply = areas.call(CHECK_TOOL["name"], {"source": text, "draft": True})
        if reply["isError"]:
            parser.error("initial draft failed: " + reply["content"][0]["text"][:256])
    server = Server(exe, areas)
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
