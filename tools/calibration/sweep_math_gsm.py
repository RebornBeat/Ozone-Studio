#!/usr/bin/env python3
"""GSM8K's worked calculations (<<expression=result>> inside each solution) against the math pipeline's Evaluate: how many give the stated result.
usage (repo root): python3 -I tools/calibration/sweep_math_gsm.py"""
import json, os, re, sys, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
L = [json.loads(l) for l in open(os.path.expanduser("~/ozone-data/real/math/gsm8k_test.jsonl"))]
calc = [(e.strip(), r.strip()) for row in L for e, r in re.findall(r'<<([^<>]+?)=([^<>]+?)>>', row["answer"])]
ok = bad = err = 0; shown = collections.Counter(); first = []
for e, r in calc:
    out = run("math", {"type": "Evaluate", "expression": e.replace("^", "**") if False else e, "variables": {}})
    got = None
    res = out.get("result") if isinstance(out, dict) else None
    v = res.get("value") if isinstance(res, dict) else None
    if isinstance(v, dict) and len(v) == 1:
        x = next(iter(v.values()))
        if isinstance(x, (int, float)): got = float(x)
        elif isinstance(x, dict) and {"numerator", "denominator"} <= set(x) and x["denominator"]: got = x["numerator"] / x["denominator"]
        elif isinstance(x, list) and len(x) == 2 and all(isinstance(t, (int, float)) for t in x) and x[1]: got = x[0] / x[1]
    rr = r.replace(",", "").replace("$", "").replace("%", "").strip()
    try: want = float(rr)
    except ValueError:
        m = __import__("re").fullmatch(r"(-?\d+)\s*/\s*(\d+)", rr)      # a stated fraction such as 3/4 (the harness could not read it before; the pipeline's 0.75 was right)
        want = int(m.group(1)) / int(m.group(2)) if m and int(m.group(2)) else None
    if not out.get("success"): err += 1; shown[str(out.get("error"))[:70]] += 1; first.append((e, r, "error"))
    elif got is None or want is None: err += 1; shown["no number in reply"] += 1; first.append((e, r, json.dumps(v)[:120]))
    elif abs(got - want) <= 1e-6 * max(1, abs(want)): ok += 1
    else:
        bad += 1
        if len(first) < 8: first.append((e, r, got, v))
print(f"calculations {len(calc)} | equal to the stated result {ok} | different {bad} | not evaluated {err}")
print("not evaluated, by reason:", dict(shown.most_common(5)))
print("different:", first)
