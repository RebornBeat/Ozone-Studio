#!/usr/bin/env python3
"""Modality sweep 4: KiCad boards — native reader against an independent s-expression reading of the same file.
usage (repo root): python3 -I tools/calibration/sweep_pcb.py"""
import glob, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run

def sexpr(text):
    stack = [[]]
    for t in re.findall(r'"(?:\\.|[^"\\])*"|[()]|[^\s()"]+', text):
        if t == "(": stack.append([])
        elif t == ")": x = stack.pop(); stack[-1].append(x)
        else: stack[-1].append(t.strip('"'))
    return stack[0][0]

for path in sorted(glob.glob(f"{R}/pcb/*.kicad_pcb")):
    tree = sexpr(open(path).read())
    kids = lambda n, *names: [c for c in n if isinstance(c, list) and c and c[0] in names]
    fps = kids(tree, "footprint", "module")
    def walk(n):
        if isinstance(n, list):
            yield n
            for c in n: yield from walk(c)
    ref = {"footprints": len(fps), "pads": sum(len(kids(f, "pad")) for f in fps), "nets": len({n[-1] for n in walk(tree) if len(n) > 1 and n[0] == "net" and isinstance(n[-1], str) and not n[-1].isdigit() and n[-1]}),
           "segments": len(kids(tree, "segment", "arc")), "vias": len(kids(tree, "via")), "zones": len(kids(tree, "zone"))}
    r = run("CAD", {"type": "ReadKicadPcb", "path": path})
    q = r.get("query_result") or r.get("result")
    if not q:
        print(os.path.basename(path), "error", r.get("error")); continue
    out = []
    for k, v in ref.items():
        mine = q.get(k)
        if k == "segments": mine = sum(g["segments"] + g["arcs"] for g in q["track_groups"])
        if k == "vias": mine = sum(g["count"] for g in q["via_groups"])
        if k == "nets": mine = [n for n in mine if n["name"]]
        mine = len(mine) if isinstance(mine, list) else mine
        out.append(f"{k} {mine}{'' if mine == v else f' (file: {v})'}")
    print(os.path.basename(path), "|", ", ".join(out))
