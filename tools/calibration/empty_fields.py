#!/usr/bin/env python3
"""Every empty (null) field in a modality's analysis of the held sample, with how many records have it empty: each one is to be read,
computed, judged, or shown to be absent from the source. usage (repo root): python3 -I tools/calibration/empty_fields.py [modality ...]"""
import collections, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pass_graph.py")).read().split('ANALYSIS = ("analysis", "result")')[0])
for m in sys.argv[1:] or sorted(S):
    try:
        crate, act = S[m](); r = run(crate, act)
    except Exception as e:
        print(f"== {m}: {e}"); continue
    a = r.get("analysis") or r.get("result") or r
    empty, total = collections.Counter(), collections.Counter()
    def walk(v, p):
        total[p] += 1
        if v is None: empty[p] += 1
        elif isinstance(v, dict):
            for k, x in v.items(): walk(x, p + "." + k)
        elif isinstance(v, list):
            for x in v: walk(x, p + "[]")
    walk(a, m)
    print(f"== {m}: " + ("; ".join(f"{k[len(m)+1:]} {n}/{total[k]}" for k, n in sorted(empty.items())) or "no empty fields"))
