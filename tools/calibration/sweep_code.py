#!/usr/bin/env python3
"""Modality sweep 6: code. Python files of this repository: functions, classes, imports and calls against Python's own ast.
usage (repo root): python3 -I tools/calibration/sweep_code.py"""
import ast, json, os, subprocess, sys, warnings
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
warnings.filterwarnings("ignore")

files = subprocess.run(["git", "ls-files", "*.py"], capture_output=True, text=True).stdout.split()
tot = {}; worst = []; samples = {}
def add(k, mine, ref):
    a = tot.setdefault(k, [0, 0, 0]); a[0] += len(mine & ref); a[1] += len(ref - mine); a[2] += len(mine - ref)
keys = None
for f in files:
    try: tree = ast.parse(open(f).read())
    except SyntaxError: continue
    r = run("code", {"type": "ParsePython", "path": os.path.abspath(f)})
    q = r.get("python_parse")
    if not q:
        worst.append((f, r.get("error"))); continue
    if q.get("error"): worst.append((f, q["error"]))
    add("imports (module, line)", {(x["module"], x["line"]) for x in q.get("imports", [])}, {(a.name, n.lineno) for n in ast.walk(tree) if isinstance(n, ast.Import) for a in n.names} | {(n.module or "", n.lineno) for n in ast.walk(tree) if isinstance(n, ast.ImportFrom)})
    fn = {(n.name, n.lineno) for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))}
    cl = {n.name for n in ast.walk(tree) if isinstance(n, ast.ClassDef)}
    add("functions (name, line)", {(x["name"], x["line"]) for x in q.get("functions", [])}, fn)
    add("classes", {x["name"] for x in q.get("classes", [])}, cl)
    def own(n):   # the calls of one function: its body, not the bodies of functions defined inside it (those have their own row)
        stack = list(n.body)   # decorators and defaults run at definition time, not when the function is called
        while stack:
            c = stack.pop()
            if isinstance(c, (ast.FunctionDef, ast.AsyncFunctionDef)): continue
            if isinstance(c, ast.Call) and isinstance(c.func, (ast.Name, ast.Attribute)):
                yield c.func.id if isinstance(c.func, ast.Name) else c.func.attr
            stack.extend(ast.iter_child_nodes(c))
    ours = {(x["line"], c.rsplit(".", 1)[-1]) for x in q.get("functions", []) for c in x.get("calls", [])}
    ref = {(n.lineno, c) for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) for c in own(n)}
    add("calls (function, name)", ours, ref)
    if ref - ours: samples.setdefault("call", []).extend((f, l, c) for l, c in sorted(ref - ours)[:2])
    ri = {(a.name, n.lineno) for n in ast.walk(tree) if isinstance(n, ast.Import) for a in n.names} | {(n.module or "", n.lineno) for n in ast.walk(tree) if isinstance(n, ast.ImportFrom)}
    oi = {(x["module"], x["line"]) for x in q.get("imports", [])}
    if ri ^ oi: samples.setdefault("import", []).append((f, sorted(ri - oi)[:2], sorted(oi - ri)[:2]))
    miss = fn - {(x["name"], x["line"]) for x in q.get("functions", [])}
    if miss: worst.append((f, sorted(miss)[:3]))
print(len(files), "files")
for k, (hit, missed, extra) in tot.items(): print(f"{k:24} found {hit}  missed {missed}  extra {extra}")
for w in worst[:8]: print("  ", w)
for k, v in samples.items(): print(k, v[:5])
