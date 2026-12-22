#!/usr/bin/env python3
"""Pack a finished Theo executable for users without Rust. Python 3.11+, standard library only.

    python tools/package.py version [--tag v1.2.3]
    python tools/package.py build windows-x64 --exe EXE [-o FOLDER]
    python tools/package.py sums FOLDER
    python tools/package.py notes -o FILE

Run it in a Git checkout. Only files known to Git end up in a package, so
private libraries and drafts stay out. The same commit, executable, Python and
Rust versions give the same archive. See docs/release.md.
"""
import argparse
import fnmatch
import gzip
import hashlib
import io
import json
import posixpath
from pathlib import Path
import re
import subprocess as sp
import sys
import tarfile
import time
import tomllib
import zipfile

import theo

ROOT = theo.ROOT
REPOSITORY = "https://github.com/Khazm0r/theo3d"
# name: (archive, executable, Rust targets)
TARGETS = {
    "windows-x64": ("zip", "theo.exe", ["x86_64-pc-windows-msvc"]),
    "macos-universal": ("tar.gz", "theo", ["aarch64-apple-darwin", "x86_64-apple-darwin"]),
    "linux-x64": ("tar.gz", "theo", ["x86_64-unknown-linux-gnu"]),
}
FILES = ("LICENSE", "AGENTS.md", "CLAUDE.md", "KI-ANLEITUNG.md", "CHANGELOG.md", "docs/*.md", "docs/schema/*",
         "docs/*/doctor.json", "examples/*", "skills/*", "tools/theo.py", "tools/mcp/*", "tools/engine/*")
# Development history. Links to these files and to pictures lead to GitHub.
LEAVE_OUT = ("docs/ergebnisse-*", "docs/plan-*", "docs/pc-*", "docs/vertrag-*", "docs/patchnotes-*", "docs/bob.md",
             "docs/benchmarks.md", "docs/architektur.md", "docs/roadmap.md", "docs/rattle.md", "docs/results.md",
             "docs/abhaengigkeiten.md", "docs/release.md")
PICTURES = (".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg")
LICENSE_FILE = re.compile(r"(licen[cs]e|copying|notice|unlicense|copyright)", re.I)

README = """# Theo3D {version}

Theo3D turns short text files into checked 3D models and complete scenes. This folder is ready to use. You need neither Rust nor a compiler. Python 3.10+ is optional, for the helpers in `tools`.

Open a terminal in this folder:

```sh
{run} info --check
{run} script examples/script/court.ths -o look --review --brief --device auto
```

The first command is a self-test and should report `"ok":true`. The second renders a courtyard from [seven lines of text](examples/script/court.ths) into `look`. Without a Vulkan GPU this can take a few minutes. Choose a new output folder for each run.

{warning}

**Working with Codex or Claude?** Open this folder in your agent. Its instructions are in [AGENTS.md](AGENTS.md). `python tools/theo.py` uses the finished executable of this folder.

[TheoScript](docs/theoscript.md) · [Catalog](docs/areas.md) · [All commands](docs/cli.md) · [Project page]({repository}#readme)

## Deutsch

Dieser Ordner ist sofort nutzbar, ohne Rust und ohne Compiler. Python ab 3.10 brauchst du nur für die Helfer in `tools`. Öffne ein Terminal in diesem Ordner und gib die beiden Befehle oben ein. Der erste prüft Theo und sollte `"ok":true` melden, der zweite rendert einen Hof in den Ordner `look`. Ohne Vulkan-GPU kann das einige Minuten dauern. Nimm für jeden Lauf einen neuen Ausgabeordner.

{warnung}

Für Codex oder Claude öffnest du einfach diesen Ordner im Agenten. Mehr auf der [Projektseite]({repository}/blob/v{version}/README.de.md).

## License

Theo3D is available under the [MIT license](LICENSE). The libraries inside the executable keep their own licenses, see [licenses](licenses).
"""
WARNINGS = {
    "windows": ("Windows may warn because the file is not signed. If you got it from the project page, choose **More info** and **Run anyway**.",
                "Windows warnt eventuell, weil die Datei nicht signiert ist. Stammt sie von der Projektseite, wähle **Weitere Informationen** und **Trotzdem ausführen**."),
    "macos": ("macOS blocks the file because it is not signed by a registered developer. If you got it from the project page, run `xattr -d com.apple.quarantine theo` once.",
              "macOS blockiert die Datei, weil sie nicht von einem registrierten Entwickler signiert ist. Stammt sie von der Projektseite, gib einmal `xattr -d com.apple.quarantine theo` ein."),
    "linux": ("It runs on x64 systems with glibc 2.17 or newer. For the GPU you need a Vulkan driver, without one Theo uses the CPU.",
              "Theo läuft auf x64-Systemen mit glibc ab 2.17. Für die GPU brauchst du einen Vulkan-Treiber, sonst rechnet Theo auf der CPU."),
}


def version():
    return tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]


def output(*cmd):
    return sp.run(cmd, cwd=ROOT, check=True, stdout=sp.PIPE).stdout


def match(name, patterns):
    return any(fnmatch.fnmatchcase(name, p) for p in patterns)


def tracked():
    """Files of the package except for the generated ones."""
    current = f"docs/patchnotes-{version()}.md"
    names = output("git", "ls-files", "-z").decode("utf-8").split("\0")[:-1]
    return sorted(n for n in names if match(n, FILES) and (n == current or not match(n, LEAVE_OUT))
                  and not (n.startswith("docs/") and n.endswith(PICTURES)))


def link_online(text, page, inside):
    """Point relative links to files missing from the package at the same version on GitHub."""
    def change(m):
        link, mark, anchor = m[2].partition("#")
        if not link or re.match(r"[a-z]+:", link):
            return m[0]
        path = posixpath.normpath(posixpath.join(posixpath.dirname(page), link))
        if path in inside or any(n.startswith(path + "/") for n in inside):
            return m[0]
        kind = "raw" if path.endswith(PICTURES) else "blob"
        return f"{m[1]}{REPOSITORY}/{kind}/v{version()}/{path}{mark}{anchor}{m[3]}"
    text = re.sub(r"(\]\()([^)\s]+)(\))", change, text)
    return re.sub(r'(<img src=")([^"]+)(")', change, text)


def crates(triples):
    """Libraries reachable from the executable on these Rust targets."""
    found = {}
    for triple in triples:
        data = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", triple))
        packages = {p["id"]: p for p in data["packages"]}
        nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
        todo, seen = [data["resolve"]["root"]], set()
        while todo:
            name = todo.pop()
            if name in seen:
                continue
            seen.add(name)
            todo += [d["pkg"] for d in nodes[name]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
        found.update({(packages[i]["name"], packages[i]["version"]): packages[i] for i in seen if packages[i]["source"]})
    return [found[k] for k in sorted(found)]


def notices(triples, linux):
    """License texts of all linked libraries, equal texts only once."""
    rust = Path(output("rustc", "--print", "sysroot").decode().strip()) / "share/doc/rust"
    apache = (rust / "licenses/Apache-2.0.txt").read_text(encoding="utf-8")
    mit = (ROOT / "LICENSE").read_text(encoding="utf-8")
    permission = mit[mit.index("Permission is hereby granted"):]
    libraries = crates(triples)
    lines = ["Third-party software in the Theo3D executable", "",
             "The Rust standard library is covered by RUST-LIBRARY.html.",
             "Each library below keeps its own license. The texts follow the list.", ""]
    texts = {}
    for p in libraries:
        name = f"{p['name']} {p['version']}"
        lines.append(f"{name}  |  {p['license'] or 'see text'}  |  https://crates.io/crates/{p['name']}/{p['version']}")
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and LICENSE_FILE.match(f.name)) if folder.is_dir() else []
        own = [f.read_text(encoding="utf-8", errors="replace") for f in files]
        if not own:
            # The published crate has no license file. Use the text named in its manifest.
            terms = re.split(r" OR |/", p["license"] or "")
            if "MIT" in terms:
                own = ["MIT License\n\nCopyright (c) " + (", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"])
                                                          or f"the authors of {p['name']}") + "\n\n" + permission]
            elif "Apache-2.0" in terms:
                own = [apache]
            elif "CC0-1.0" in terms:
                own = ["Dedicated to the public domain under CC0 1.0.\nhttps://creativecommons.org/publicdomain/zero/1.0/legalcode"]
            else:
                raise ValueError(f"No license text for {name}")
        for text in own:
            text = "\n".join(s.rstrip() for s in text.strip("\ufeff\r\n ").splitlines())
            texts.setdefault(text, []).append(name)
    if linux:
        # Zig links its small runtime and unwinder. Both come from LLVM and Zig.
        lines.append("LLVM compiler-rt and libunwind  |  Apache-2.0 WITH LLVM-exception  |  https://llvm.org")
        lines.append("Zig compiler_rt  |  MIT  |  https://ziglang.org")
        exception = (rust / "licenses/LLVM-exception.txt").read_text(encoding="utf-8").strip()
        texts.setdefault(apache.strip() + "\n\n" + exception, []).append("LLVM compiler-rt and libunwind")
        texts.setdefault("The MIT License (Expat)\n\nCopyright (c) Zig contributors\n\n" + permission.strip(), []).append("Zig compiler_rt")
    for text, users in texts.items():
        lines += ["", "=" * 78, ", ".join(dict.fromkeys(users)), "-" * 78, "", text]
    return "\n".join(lines).encode("utf-8") + b"\n", (rust / "COPYRIGHT-library.html").read_bytes()


def contents(target, exe):
    """All files of a package as {name: bytes}."""
    _, binary, triples = TARGETS[target]
    info = theo.invoke(exe.resolve(), "info")
    ident = theo.source_id()
    if (info["theo"], info["source_id"], info["gpu_build"]) != (version(), ident, True):
        raise ValueError("The executable was not built from this checkout with default features")
    body = exe.read_bytes()
    system = target.split("-")[0]
    warning, warnung = WARNINGS[system]
    names = tracked()
    made = {
        binary: body,
        "README.md": README.format(version=version(), run=".\\theo.exe" if system == "windows" else "./theo",
                                   repository=REPOSITORY, warning=warning, warnung=warnung).encode("utf-8"),
        theo.PACKAGE: (json.dumps({"v": 1, "theo": version(), "target": target, "exe": binary, "source_id": ident,
                                   "sha256": hashlib.sha256(body).hexdigest()}, indent=2) + "\n").encode(),
    }
    made["licenses/THIRD-PARTY.txt"], made["licenses/RUST-LIBRARY.html"] = notices(triples, system == "linux")
    # The page of the repository has the same name but other content than ours.
    inside = {*names, *made} - {"README.md"}
    for name in names:
        data = (ROOT / name).read_bytes()
        made[name] = link_online(data.decode("utf-8"), name, inside).encode("utf-8") if name.endswith(".md") else data
    return made


def write(path, top, files, binary, stamp):
    names = sorted(files)
    def mode(name):
        return 0o755 if name == binary else 0o644
    if path.suffix == ".zip":
        with zipfile.ZipFile(path, "x", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for name in names:
                entry = zipfile.ZipInfo(f"{top}/{name}", time.gmtime(stamp)[:6])
                entry.create_system = 3
                entry.external_attr = (0o100000 | mode(name)) << 16
                entry.compress_type = zipfile.ZIP_DEFLATED
                z.writestr(entry, files[name])
        return
    with path.open("xb") as raw, gzip.GzipFile("", "wb", 9, raw, mtime=stamp) as packed, \
            tarfile.open(fileobj=packed, mode="w", format=tarfile.PAX_FORMAT) as t:
        for name in names:
            entry = tarfile.TarInfo(f"{top}/{name}")
            entry.size, entry.mode, entry.mtime = len(files[name]), mode(name), stamp
            t.addfile(entry, io.BytesIO(files[name]))


def archives():
    return {t: f"theo3d-{version()}-{t}.{spec[0]}" for t, spec in TARGETS.items()}


def build(target, exe, folder):
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / archives()[target]
    files = contents(target, exe)
    write(path, f"theo3d-{version()}-{target}", files, TARGETS[target][1],
          int(output("git", "log", "-1", "--format=%ct")))
    print(json.dumps({"ok": True, "file": str(path), "files": len(files), "bytes": path.stat().st_size}))


def sums(folder):
    expected = sorted(archives().values())
    found = sorted(p.name for p in folder.iterdir() if p.name != "SHA256SUMS.txt")
    if found != expected:
        raise ValueError(f"Expected {expected}, found {found}")
    lines = [f"{hashlib.sha256((folder / n).read_bytes()).hexdigest()}  {n}\n" for n in expected]
    (folder / "SHA256SUMS.txt").write_text("".join(lines), encoding="ascii", newline="\n")
    print("".join(lines), end="")


def notes(path):
    page = f"docs/patchnotes-{version()}.md"
    text = (ROOT / page).read_text(encoding="utf-8")
    # The release already carries the title.
    text = re.sub(r"\A# .*\n+", "", text)
    path.write_text(link_online(text, page, set()), encoding="utf-8", newline="\n")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="command", required=True)
    c = sub.add_parser("version", help="Print the version and compare it with a tag")
    c.add_argument("--tag")
    c = sub.add_parser("build", help="Write one archive")
    c.add_argument("target", choices=TARGETS)
    c.add_argument("--exe", type=Path, required=True)
    c.add_argument("-o", "--out", type=Path, default=ROOT / "out/packages")
    c = sub.add_parser("sums", help="Require all archives and write SHA256SUMS.txt")
    c.add_argument("folder", type=Path)
    c = sub.add_parser("notes", help="Write the patch notes with links that work on a release page")
    c.add_argument("-o", "--out", type=Path, required=True)
    args = p.parse_args()
    if args.command == "version":
        if args.tag is not None and args.tag != "v" + version():
            raise ValueError(f"Tag {args.tag} does not match version {version()} in Cargo.toml")
        print(version())
    elif args.command == "build":
        build(args.target, args.exe, args.out)
    elif args.command == "sums":
        sums(args.folder)
    else:
        notes(args.out)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, KeyError, sp.SubprocessError) as exc:
        sys.exit(f"package.py: {exc}")
