#!/usr/bin/env python3
"""The math structure parser on every inline / display formula of ProofNet (371 textbook statements, LaTeX): how many are read with no gap, which gaps remain,
and whether each structure in the tree matches the commands counted in the source text (frac, sqrt, int, sum, prod, lim, matrices, quantifiers, set builder).
usage (repo root): python3 -I tools/calibration/sweep_math_structure.py"""
import collections, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
R = os.path.expanduser("~/ozone-data/real/math/")
segs = []
for f in ("proofnet_test.jsonl", "proofnet_valid.jsonl"):
    for row in map(json.loads, open(R + f)):
        t = row["nl_statement"]
        segs += [m.strip() for m in re.findall(r"\$\$(.+?)\$\$", t, re.S)]
        t2 = re.sub(r"\$\$.+?\$\$", " ", t, flags=re.S)
        segs += [m.strip() for m in re.findall(r"\$(.+?)\$", t2, re.S)]
segs = [s for s in segs if s]
def count(n, kind):
    return (n.get("node_type") == kind) + sum(count(c, kind) for c in n.get("children", []))
CHECK = [("\\frac", ["Fraction", "Derivative"]), ("\\sqrt", ["Root"]), ("\\int", ["Integral"]), ("\\sum", ["Sum"]), ("\\prod", ["Product"]), ("\\lim", ["Limit"]),
         ("\\begin{pmatrix}", ["Matrix"]), ("\\forall", ["Quantifier"]), ("\\exists", ["Quantifier"]), ("\\cup", ["SetOp"]), ("\\cap", ["SetOp"])]
clean = gapped = 0; why = collections.Counter(); mism = collections.Counter(); agree = collections.Counter(); types = collections.Counter()
for s in segs:
    r = run("math", {"type": "ParseExpression", "expression": s, "format": "LaTeX", "extract_variables": True, "simplify": False, "judge": False})
    if not r.get("success"): why["no result: " + str(r.get("error"))[:50]] += 1; continue
    p = r["result"]; norm = p.get("normalized") or ""
    if "gap(s) kept" in norm:
        gapped += 1
        for g in re.findall(r"(command \\\\\w+|unexpected \S+|expected '.'|environment \w+|never closed|ends where)", norm): why[g] += 1
    else: clean += 1
    def walk(n):
        types[n["node_type"]] += 1
        for c in n.get("children", []): walk(c)
    walk(p["ast"])
    for cmd, kinds in CHECK:
        k = len(re.findall(re.escape(cmd), s))
        if k:
            got = sum(count(p["ast"], x) for x in kinds)
            (agree if got >= k else mism)[cmd] += 1
print(f"formulas {len(segs)} | read with no gap {clean} | with gaps kept {gapped}")
print("structures built:", dict(types.most_common(30)))
print("source command -> tree structure agrees:", dict(agree), "| tree has fewer:", dict(mism))
print("gaps by kind:", dict(why.most_common(12)))
