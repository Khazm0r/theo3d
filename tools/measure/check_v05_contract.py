"""Audit one CLI run per fixed task, including rejected proposals, fresh rebuilds and MCP text costs."""
import argparse
from collections import Counter
import concurrent.futures as cf
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile

import check_v05_dev as dev
from check_v05_mcp import ADAPTER, INIT, invoke, packet, payload

ROOT = Path(__file__).resolve().parents[2]
FROZEN = "d8a82adb216170bb1cadad507347175d45108fdd3c32bf714e60489d2fbb7170"
REPLIES = {"improved", "recovered"}


def save(path, data):
    with path.open("xb") as f:
        f.write((json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode())


def capture(exe, task):
    body = dev.compact(task["job"])
    item = dict(id=task["id"], request=body)
    try:
        p = sp.run([exe, "agent", "-", "--trace", "--source"], input=body.encode(), capture_output=True, timeout=90)
        item.update(status=p.returncode, response=p.stdout.decode(), stderr=p.stderr.decode())
    except (OSError, UnicodeError, sp.TimeoutExpired) as e:
        item["failure"] = type(e).__name__
    return item


def events(raw):
    # Count the original serialized lines. Python would e.g. pad exponents.
    pos = raw.index(',"trace":[') + len(',"trace":[')
    decoder = json.JSONDecoder()
    while raw[pos] != "]":
        _, end = decoder.raw_decode(raw, pos)
        yield raw[pos:end] + "\n"
        pos = end + (raw[end] == ",")


def decimal(x):
    return Decimal(str(x))


def amend(task, info, setting):
    # Independent materialization of the generated tasks' integer grids.
    # Byte positions refer to the unmodified job. Never substitute by text.
    source = task["job"]["model"].encode()
    for entry in reversed(info):
        name = entry["name"]
        lo, hi, step = map(decimal, task["job"]["edit"][name])
        at, end = entry["at"], entry["end"]
        original = decimal(source[at:end].decode())
        current = decimal(setting[name])
        assert original == decimal(entry["start"])
        assert lo <= current <= hi and (current - lo) % step == 0
        if original != current:
            source = source[:at] + format(current.normalize(), "f").encode() + source[end:]
    return source.decode()


def distance(goal, x):
    if "target" in goal:
        v, t = goal["target"], goal.get("tol", 0)
        return max(0, v - t - x, x - (v + t))
    return max(0, goal.get("min", x) - x, x - goal.get("max", x))


def verify(exe, row, sample):
    assert row["id"] == sample["id"] and not sample["stderr"]
    raw = sample["response"]
    answer = json.loads(raw)
    assert answer["v"] == 1 and sample["status"] in (0, 4)
    assert answer["ok"] == (sample["status"] == 0) == (answer["stop"] == "solved")
    group, truth = row["group"], row["oracle"]
    expected = {k: v for k, v in truth.items() if k != "stop"}
    achieved = expected == answer["values"]
    if group == "stop":
        end = truth["stop"]
        allowed = {"exhausted", "stalled"} if end == "search" else {end}
        achieved &= answer["stop"] in allowed and not answer["ok"] and answer["valid"] and bool(answer["open"])
    else:
        achieved &= answer["ok"] and answer["valid"] and not answer["open"]
    job = row["job"]
    if group == "control":
        achieved &= not answer["trace"] and answer["source"] == job["model"]
    counter = answer["used"]
    lines = list(events(raw))
    trace = answer["trace"]
    assert trace == [json.loads(e) for e in lines]
    assert len(trace) == counter["trials"] and answer["meter"] == "utf8-bytes"
    assert sum(len(e.encode()) for e in lines) == counter["token_bound"] <= answer["budget"]["tokens"]
    assert sum(len(e["set"]) for e in trace) == counter["changes"] <= answer["budget"]["changes"]
    baseline = {e["name"]: e["start"] for e in answer["edit"]}
    assert set(baseline) == set(job["edit"])
    best, kept = 0, 0
    check = dev.cli(exe, job, "--check")
    assert answer["initial"] == {k: check[k] for k in ("got", "error") if k in check}
    for i, step in enumerate(trace, 1):
        assert step["parent"] == best and step["n"] == i and step["set"]
        assert all(baseline[k] != x for k, x in step["set"].items())
        changed = dict(baseline, **step["set"])
        src = amend(row, answer["edit"], changed)
        fresh = dev.cli(exe, dict(job, model=src), "--check")
        if not fresh["valid"]:
            assert step["error"]["err"] == fresh["error"]["err"]
            verdict = "invalid"
        else:
            old = check.get("got", [])
            new = fresh["got"]
            assert step["delta"] == [[j, x] for j, x in enumerate(new) if j >= len(old) or old[j] != x]
            if not check["valid"]:
                verdict = "recovered"
            else:
                before = [distance(g, x) for g, x in zip(job["goals"], old)]
                after = [distance(g, x) for g, x in zip(job["goals"], new)]
                blocked = [j for j, (a, b) in enumerate(zip(before, after)) if b > a]
                assert step.get("blocked", []) == blocked
                verdict = "regression" if blocked else ("unchanged" if before == after else "improved")
        assert step["result"] == verdict
        if verdict in REPLIES:
            kept += 1
            best, baseline, check = i, changed, fresh
    assert (answer["best"], counter["kept"]) == (best, kept)
    assert baseline == answer["values"]
    if check["valid"]:
        assert amend(row, answer["edit"], baseline) == answer["source"]
    for field in ("valid", "got", "ok", "open", "error"):
        assert check.get(field) == answer.get(field)
    p = sp.run([exe, "agent", "-", "--source"], input=sample["request"].encode(), capture_output=True, timeout=90)
    assert p.returncode == sample["status"] and not p.stderr
    ordinary = p.stdout.decode()
    assert json.loads(ordinary) == {k: v for k, v in answer.items() if k not in ("trace", "edit", "initial", "budget", "meter")}
    return dict(id=row["id"], group=group, met=bool(achieved), initial=bool(achieved and answer["ok"] and not trace),
                first=bool(achieved and answer["ok"] and len(trace) == 1), stop=answer["stop"],
                rejected=len(trace)-kept, **counter), lines, ordinary


def mcp(exe, tasks, results):
    requests = [packet(1, "initialize", **INIT), packet(None, "notifications/initialized"), packet(2, "tools/list")]
    requests.extend(invoke(i, t["job"], trace=True) for i, t in enumerate(tasks, 3))
    with tempfile.TemporaryDirectory() as temp:
        p = sp.run([sys.executable, "-B", "-I", ADAPTER, "--theo", exe], cwd=temp,
                   input=b"".join(requests), capture_output=True, timeout=180, check=True)
        assert not p.stderr and not list(Path(temp).iterdir())
    replies = p.stdout.decode().splitlines(keepends=True)
    assert len(replies) == len(tasks)+2
    data = [json.loads(s) for s in replies]
    assert [row["id"] for row in data] == list(range(1, len(data)+1))
    for reply, sample in zip(data[2:], results):
        assert not reply["result"]["isError"]
        assert payload(reply) == json.loads(sample["response"])
    return dict(sent=[x.decode() for x in requests], received=replies)


def tokens(measure, exe, tasks, samples, checks, messages):
    texts = []
    def add(s):
        texts.append(s)
        return len(texts)-1
    setup = {"skill": add((ROOT / "skills/theo/SKILL.md").read_bytes().decode()),
             "agent": add((ROOT / "skills/theo/references/agent.md").read_bytes().decode()),
             "v3": add((ROOT / "skills/theo/references/v3.md").read_bytes().decode()),
             "spec": add(sp.check_output([exe, "spec", "agent", "goals", "budget"]).decode()),
             "tools_list_reply": add(messages["received"][1])}
    handshake = [add(line) for line in messages["sent"][:3]+messages["received"][:2]]
    indices = []
    for i, (row, sample, (summary, lines, plain)) in enumerate(zip(tasks, samples, checks)):
        rejected = [line for line in lines if json.loads(line)["result"] not in REPLIES]
        indices.append(dict(script=[add(row["job"]["model"])], job=[add(sample["request"])],
                            reply=[add(plain)], trace_reply=[add(sample["response"])],
                            events=[add(line) for line in lines], rejected=[add(line) for line in rejected],
                            rpc_in=[add(messages["sent"][i+3])], rpc_out=[add(messages["received"][i+2])]))
    counts = json.loads(sp.check_output([measure, "count-batch"], input=dev.compact(texts).encode(), timeout=120))
    assert len(texts) == len(counts) and all(c["bytes"] == len(s.encode()) for c, s in zip(counts, texts))
    def cost(ids):
        return sum(counts[i]["tokens"] for i in ids)
    fixed = {name: counts[i]["tokens"] for name,i in setup.items()}
    fixed["handshake_incl_list"] = cost(handshake)
    totals = Counter()
    for (r, _, _), index in zip(checks, indices):
        r["tokens"] = {name: cost(ids) for name,ids in index.items()}
        assert r["tokens"]["events"] <= r["token_bound"]
        totals.update(r["tokens"])
    docs = sum(fixed[k] for k in ("skill", "agent", "v3", "spec"))
    return dict(encoding="tiktoken-rs 0.12.1 o200k_base ordinary", fixed=fixed, totals=dict(totals),
                cli_compact=totals["job"]+totals["reply"], cli_trace=totals["job"]+totals["trace_reply"],
                mcp_including_handshake=totals["rpc_in"]+totals["rpc_out"]+fixed["handshake_incl_list"],
                mcp_with_all_docs=totals["rpc_in"]+totals["rpc_out"]+fixed["handshake_incl_list"]+docs,
                transmitted_images=0, image_tokens=0, llm_calls=0)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("measure", type=Path)
    p.add_argument("-o", type=Path, required=True, help="new directory for the original replies and audit")
    p.add_argument("--cases", type=Path, help="predeclared file, omit for a 20-case development check")
    p.add_argument("--revision", default="development")
    a = p.parse_args()
    exe, measure = a.exe.resolve(), a.measure.resolve()
    if a.cases:
        raw = a.cases.read_bytes()
        assert sha256(raw).hexdigest() == FROZEN
        tasks = json.loads(raw)["cases"]
        assert Counter(x["group"] for x in tasks) == {"correct":60,"control":12,"stop":24}
        assert len({x["id"] for x in tasks}) == 96
    else:
        tasks = dev.generate(n=2)
    a.o.mkdir(exist_ok=False)
    version = sp.check_output([exe, "--version"]).decode().strip()
    assert version.startswith("theo ") and tuple(map(int,version.split()[1].split("."))) >= (0,5,0)
    with cf.ThreadPoolExecutor(4) as pool:
        samples = list(pool.map(lambda row: capture(exe, row), tasks))
    # Persist *all* original calls before interpreting or retrying any of them.
    save(a.o / "capture.json", dict(sha256=FROZEN if a.cases else None, version=version,
                                  revision=a.revision, binary=sha256(exe.read_bytes()).hexdigest(), samples=samples))
    print("captured",len(samples),flush=True)
    with cf.ThreadPoolExecutor(4) as pool:
        checks = list(pool.map(lambda pair: verify(exe, *pair), zip(tasks, samples)))
    messages = mcp(exe, tasks, samples)
    save(a.o / "mcp.json", messages)
    ledger = tokens(measure, exe, tasks, samples, checks, messages)
    rows = [r for (r, _, _) in checks]
    def group(part):
        subset = [r for r in rows if r["group"] == part]
        return dict(n=len(subset), stops=dict(Counter(r["stop"] for r in subset)),
                    **{key:sum(r[key] for r in subset) for key in
                        ["met","initial","first","trials","changes","rejected","kept","token_bound"]})
    groups = {g:group(g) for g in ("correct","control","stop")}
    pixels = sum(sum(v.get("size",[128,128])[0]*v.get("size",[128,128])[1] for v in x["job"].get("views",{}).values())
                 *(1+r["trials"]) for x,r in zip(tasks,rows))
    passed = (groups["correct"]["met"] >= .9 * groups["correct"]["n"] and
              all(groups[k]["met"] == groups[k]["n"] for k in ("control","stop")))
    report = dict(accepted=passed, groups=groups, tokens=ledger, scheduled_id_pixels=pixels,
                  checks=sum(1+r["trials"] for r in rows), missed=[r["id"] for r in rows if not r["met"]], rows=rows)
    save(a.o / "summary.json", report)
    print(groups, report["missed"], flush=True)
    print(ledger,flush=True)
    if not passed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
