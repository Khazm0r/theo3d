"""Commit to fresh parameter values before implementing the solver. Never run Theo here."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import random
import secrets


def series(seed):
    rng = random.Random(seed)
    point = rng.randint
    pair = lambda a, b: rng.sample(range(a, b + 1), 2)
    mm = lambda x: x / 1000
    cases = []

    def goal(metric, value, via=None, tol=1e-10, **other):
        row = dict(metric=metric, target=value, tol=tol, **other)
        if via is not None:
            row["via"] = via.split()
        return row

    def add(family, model, edit, goals, expected, group="correct", views=(), **limits):
        budget = dict(changes=48, tokens=16384, ms=30000, stall=20)
        budget.update(limits)
        job = dict(v=1, model="v3;" + model, edit=edit, goals=goals, budget=budget)
        if views:
            job["views"] = {key: {"height": .128, "size": [128, 128]} for key in views}
        cases.append(dict(id=f"{family}-{run+1}", group=group, job=job, oracle=expected))

    for run in range(6):
        w, want = pair(7, 95)
        t = point(2, 6)
        add("width", f"w={w}mm;t={t}mm;b(w,51mm,t)", {"w": [5, 96, 1], "t": [1, 9, 1]},
            [goal("size.x", mm(want), "w"), goal("size.z", mm(t), "")], {"w": want, "t": t})
        p, q = pair(10, 52)
        a, b = 2 * point(1, 4), 2 * point(1, 4)
        add("gap", f"p={p}mm;parts(A=b({a}mm),B=b({b}mm)@x(p))", {"p": [0, 60, 1]},
            [goal("gap.x", mm(q - (a + b) / 2), "p", part="A", other="B")], {"p": q})
        w, want = pair(2, 22)
        length = point(3, 37)
        add("volume", f"s={w}mm;b(s,s,{length}mm)", {"s": [1, 25, 1]},
            [goal("volume", want * want * length * 1e-9, tol=1e-13)], {"s": want})
        shift, target = pair(3, 25)
        add("coupled", f"a=-{shift}mm;zwei={shift}mm;parts(L=b(2mm)@x(a),R=b(2mm)@x(zwei))",
            {"a": [-30, -1, 1], "zwei": [1, 30, 1]},
            [goal("center.x", 0), goal("gap.x", mm(2 * target - 2), part="L", other="R")],
            {"a": -target, "zwei": target})
        r = point(4, 20)
        add("invalid", "r=0mm;c(r,7mm,24)", {"r": [0, 30, 1]},
            [goal("size.y", mm(r * 2))], {"r": r})
        count, want = pair(1, 7)
        add("holes", f"n={count};b(90mm,20mm,3mm)-row(c(2mm,8mm,12)@x(-30mm),n,x(10mm))",
            {"n": [1, 7, 1]}, [goal("genus", want)], {"n": want})
        w, want = [2 * x for x in pair(6, 40)]
        d, depth = [2 * x for x in pair(6, 34)]
        add("views", f"w={w}mm;d={d}mm;b(w,d,18mm)", {"d": [8, 92, 2], "w": [8, 92, 2]},
            [goal("width", want, "w", view="front"), goal("height", depth, "d", view="top"),
             goal("height", 18, "", view="front")], {"d": depth, "w": want}, views=("top", "front"))
        seg, need = pair(6, 60)
        add("facets", f"n={seg};c(15mm,20mm,n)", {"n": [5, 64, 1]},
            [{"metric": "triangles", "min": 4 * need, "max": 4 * need + 1}], {"n": need})
        start, aim = point(-18, 18), point(33, 41)
        add("occlusion",
            f"p={start}mm;parts(Key=b(16mm,4mm,12mm)@x(p),Guard=b(48mm,4mm,24mm)@y(-16mm))",
            {"p": [-50, 50, 1]},
            [goal("pixels", 16 * 12, "p", view="front", part="Key"),
             goal("pixels", 4 * 16, "", view="top", part="Key"),
             goal("pixels", 16 * 12, "p", view="front", part="Key", rect=[64 + aim - 8, 58, 16, 12])],
            {"p": aim}, views=("front", "top"))
        x, target = pair(-24, 24)
        w, want = pair(8, 27)
        add("ends", f"x0={x}mm;w={w}mm;b(w,3mm,4mm)@x(x0)",
            {"x0": [-28, 28, 1], "w": [4, 30, 1]},
            [goal("min.x", mm(target - want / 2)), goal("max.x", mm(target + want / 2))],
            {"x0": target, "w": want})

        n = point(12, 45)
        model = f"w={n}mm;b(w,4mm,8mm)"
        allowed = {"w": [1, 80, 1]}
        add("satisfied", model, allowed, [goal("size.x", mm(n))], {"w": n}, "control")
        add("frozen", model, {}, [goal("triangles", 12)], {}, "control")
        open_goals = [goal("size.x", mm(n + 5))]
        add("budget", model, allowed, open_goals, {"stop": "changes", "w": n}, "stop", changes=0)
        why = ["tokens", "time"][run % 2]
        add("limit", model, allowed, open_goals, {"stop": why, "w": n}, "stop",
            **{("ms" if why == "time" else why): 0})
        add("protected", model, allowed, [goal("size.x", mm(n)), *open_goals],
            {"stop": "search", "w": n}, "stop", stall=6)
        add("bounds", model, {"w": [n - 2, n + 2, 1]}, open_goals,
            {"stop": "search", "w": n + 2}, "stop")
    assert len(cases) == len({row["id"] for row in cases}) == 96
    rng.shuffle(cases)
    return cases


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("target", type=Path)
    p.add_argument("--seed", help="reproduce a previously opened series")
    args = p.parse_args()
    seed = args.seed or secrets.token_hex(24)
    raw = json.dumps(dict(seed=seed, cases=series(seed)), indent=2, ensure_ascii=False).encode() + b"\n"
    with args.target.open("xb") as f:
        f.write(raw)
    print(sha256(raw).hexdigest())
