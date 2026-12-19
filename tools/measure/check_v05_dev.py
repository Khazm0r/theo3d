"""Known development tasks with exact oracles, independent of the reserved parameters."""
import argparse
from collections import Counter
import concurrent.futures as cf
import json
import math
from pathlib import Path
import random
import statistics
import subprocess as sp


def generate(seed="theo-dev-05", n=16):
    rng = random.Random(seed)
    pair = lambda a, b: rng.sample(range(a, b + 1), 2)
    rows = []

    def goal(metric, value, **extra):
        return dict(metric=metric, target=value, tol=1e-12, **extra)

    def add(family, src, rules, want, goals, **extras):
        job = dict(v=1, model=f"v3;{src}", edit=rules, goals=goals, **extras)
        rows.append(dict(id=f"{family}-{i + 1}", job=job, oracle=want, group="correct"))

    for i in range(n):
        u, v = pair(3, 92)
        p, q = pair(2, 54)
        w, h = pair(3, 47)
        a, b = pair(-36, 36)
        add("cube", f"a={u}mm;b(a)", {"a": [1, 100, 1]}, {"a": v}, [goal("volume", (v / 1000)**3)])
        add("oval", f"d={p}mm;sc(c(d,7mm,32),[2,.5,1])", {"d": [1, 60, 1]}, {"d": q},
            [goal("area", 32 * (q / 1000)**2 * math.sin(math.pi / 16)
                  + .007 * q / 1000 * sum(math.hypot(
                      2 * (math.cos((k + 1) * math.pi / 16) - math.cos(k * math.pi / 16)),
                      .5 * (math.sin((k + 1) * math.pi / 16) - math.sin(k * math.pi / 16))) for k in range(32)))])
        add("panels", f"ua={u}mm;hb={p}mm;xc={w}mm;parts(A=b(ua,10mm,9mm),B=b(2mm,hb,xc)@x(100mm))",
            {"ua": [1, 100, 1], "hb": [1, 60, 1], "xc": [1, 60, 1]}, {"ua": v, "hb": q, "xc": h},
            [goal("size.x", v / 1000, part="A"), goal("size.y", q / 1000, part="B"),
             goal("size.z", h / 1000, part="B")])
        add("centred", f"u={u}mm;d={p}mm;b(4mm,d,u)@z(d-u/2)",
            {"u": [1, 100, 1], "d": [1, 60, 1]}, {"u": v, "d": q},
            [goal("min.z", (q-v) / 1000), goal("max.z", q / 1000)])
        add("mix", f"off={a}cm;span={w}cm;parts(A=b(1cm)@y(off-span),B=b(2cm)@y(off+span))",
            {"off": [-40, 40, 1], "span": [1, 50, 1]}, {"off": b, "span": h},
            [goal("center.y", (b-h) / 100, part="A"), goal("center.y", (b+h) / 100, part="B")])
        add("reverse", f"w={w}mm;parts(B=b(w),A=b(10mm)@x(130mm-w*2))", {"w": [1, 52, 1]}, {"w": h},
            [goal("gap.x", (125 - h * 2.5) / 1000, part="B", other="A")])
        side = 4 + 2 * rng.randint(1, 10)
        add("mask", f"off={a}mm;b({side}mm,8mm,6mm)@y(off)", {"off": [-50, 50, 1]}, {"off": b},
            [goal("coverage", 1, rect=[64-side//2, 60-b, side, 8], view="top")],
            views={"top": {"height": .128, "size": [128, 128]}})
        add("angles", f"d={p}deg;r(b(31mm,2mm,4mm),d)", {"d": [0, 60, 1]}, {"d": q},
            [goal("size.y", .031 * math.sin(math.radians(q)) + .002 * math.cos(math.radians(q)))])
        add("udep", f"d={u}mm;t={p}mm;h={w}mm;b(d,t,h)@[t,h,d]",
            {"d": [1, 100, 1], "t": [1, 60, 1], "h": [1, 60, 1]}, {"d": v, "t": q, "h": h},
            [goal("max.x", (q + v/2) / 1000), goal("max.y", (h + q/2) / 1000),
             goal("max.z", (v + h/2) / 1000)])
        add("invalid", "junk=1;high=0mm;rad=-1mm;parts(A=b(junk),B=c(radius=rad,height=high,segments=12))",
            {"junk": [0, 30, 1], "high": [0, 100, 1], "rad": [-1, 60, 1]}, {"junk": 1, "high": v, "rad": q},
            [goal("size.x", q / 500, part="B"), goal("size.z", v / 1000, part="B")])
    return rows


def compact(data):
    return json.dumps(data, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def cli(exe, job, *flags):
    p = sp.run([exe, "agent", "-", *flags], input=compact(job).encode(), capture_output=True, timeout=90)
    if p.stderr or p.returncode not in (0, 4):
        raise RuntimeError((p.returncode, p.stdout[:1200], p.stderr[:800]))
    out = json.loads(p.stdout)
    assert out["v"] == 1 and out["ok"] == (p.returncode == 0)
    return out


def evaluate(exe, row):
    got = cli(exe, row["job"], "--trace", "--source")
    return dict(id=row["id"], ok=got["ok"] and got["values"] == row["oracle"], stop=got["stop"],
                trials=got["used"]["trials"], kept=got["used"]["kept"], edits=got["used"]["changes"],
                cost=got["used"]["token_bound"], values=got["values"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("-o", type=Path, required=True)
    p.add_argument("--seed", default="theo-dev-05")
    p.add_argument("--n", type=int, default=16)
    a = p.parse_args()
    jobs = generate(a.seed, a.n)
    with cf.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(lambda row: evaluate(a.exe.resolve(), row), jobs))
    summary = {}
    for family in dict.fromkeys(r["id"].split("-")[0] for r in rows):
        sub = [r for r in rows if r["id"].startswith(family + "-")]
        v = dict(solved=sum(r["ok"] for r in sub), n=len(sub),
                 first=sum(r["ok"] and r["trials"] == 1 for r in sub), stops=dict(Counter(r["stop"] for r in sub)),
                 median_trials=statistics.median(r["trials"] for r in sub))
        summary[family] = v
        print(family, v["solved"], v["first"], v["median_trials"], v["stops"])
    report = dict(seed=a.seed, n=a.n, summary=summary, rows=rows)
    a.o.write_bytes((json.dumps(report, indent=2)+"\n").encode())
    print("solved / first / total", sum(r["ok"] for r in rows),
          sum(r["ok"] and r["trials"] == 1 for r in rows), len(rows))


if __name__ == "__main__":
    main()
