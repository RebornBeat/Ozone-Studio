#!/usr/bin/env python3
"""MaxQuant proteinGroups.txt against a csv-module reading of the same columns.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_forka_mq.py"""
import collections, csv, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
p = f"{R}/formats/proteomics/proteinGroups.txt"
csv.field_size_limit(10**9)
rows = list(csv.DictReader(open(p), delimiter="\t"))
flag = lambda r: any(r.get(k) == "+" for k in ("Reverse", "Potential contaminant", "Contaminant", "Only identified by site"))
kept = [r for r in rows if not flag(r)]   # this action applies no Q-value threshold
samples = [c[len("LFQ intensity "):] for c in rows[0] if c.startswith("LFQ intensity ")] or [c[len("Intensity "):] for c in rows[0] if c.startswith("Intensity ")]
r = run("proteomics", {"type": "ReadProteinGroups", "path": p, "project_id": 0})
if not r.get("success"):
    print("ours:", r.get("error")); sys.exit()
g = r.get("graph") or {}; q = r.get("query_result") or {}
kinds = collections.Counter(str(x.get("node_type")) for x in g.get("nodes", []))
print("reference rows", len(rows), "| kept", len(kept), "| flagged", sum(map(flag, rows)), "| samples", len(samples))
print("ours nodes", dict(kinds))
print("ours query", json.dumps({k: (len(v) if isinstance(v, list) else v) for k, v in q.items()})[:600])
print("protein nodes = kept rows:", kinds.get("ProteinNode") == len(kept))
pref = "LFQ intensity " if any(c.startswith("LFQ intensity ") for c in rows[0]) else "Intensity "
values = sum(1 for r in kept for x in samples if r.get(pref + x) and float(r[pref + x]) > 0)
print("abundance nodes", kinds.get("ExpressionNode"), "| non-zero abundances in the file", values)
