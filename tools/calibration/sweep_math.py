#!/usr/bin/env python3
"""Modality sweep 5: math expression study against sympy (values at random points, derivatives, equivalence).
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_math.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import sympy as sp

lines = ["(x+1)^2", "x^2+2*x+1", "sin(x)^2+cos(x)^2", "1", "exp(x)*log(x)", "sqrt(x^2+y^2)", "a*(b+c)", "a*b+a*c", "x^3-3*x+2", "(x-1)^2*(x+2)", "E = m*c^2", "1/(1-x)", "tan(x)", "sin(x)/cos(x)"]
diffs = [["x^3-3*x+2", "x"], ["exp(x)*log(x)", "x"], ["sin(x)*cos(x)", "x"], ["sqrt(x^2+y^2)", "y"], ["a*x^2+b*x+c", "x"]]
r = run("math", {"type": "ExprStudy", "lines": lines, "diffs": diffs})
q = r.get("expr_study") or r.get("result") or r.get("data") or r
print(r.get("success"), r.get("error"), list(q.keys()) if isinstance(q, dict) else type(q))
print(json.dumps(q)[:2500])

def P(s): return sp.sympify(s.replace("^", "**"), locals={"E": sp.Symbol("E"), "c": sp.Symbol("c")})
good = 0
for d, (e, x) in zip(q["diffs"], diffs):
    ok = sp.simplify(P(d["derivative"]) - sp.diff(P(e), sp.Symbol(x))) == 0
    good += ok
    if not ok: print("derivative DIFFERS", e, d["derivative"])
print("derivatives equal to sympy:", good, "of", len(diffs))
rest = {k: v for k, v in q.items() if k not in ("diffs", "lines")}
print("other keys", rest)
print("per line keys", list(q["lines"][0].keys()))
