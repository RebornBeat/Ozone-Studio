#!/usr/bin/env python3
"""Modality sweep 2b: 3D meshes against trimesh. usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_mesh.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import trimesh
for name in ("stanford-bunny.obj", "spot.obj", "Duck.glb"):
    r = run("3D", {"type": "StudyMesh", "data": {"FromFile": {"file_path": f"{R}/mesh/{name}", "object_name": None}}})
    q = r.get("query_result") or {}
    st = q if isinstance(q, list) else q.get("studies") or q.get("meshes")
    if not st:
        print(name, "no studies | success", r.get("success"), str(r.get("error"))[:200], json.dumps(q)[:500]); continue
    o = st[0]
    m = trimesh.load(f"{R}/mesh/{name}", force="mesh", process=False)
    w = trimesh.Trimesh(m.vertices, m.faces, process=False); w.merge_vertices(merge_tex=True, merge_norm=True)   # weld by position, as ours does
    def row(k, mine, ref, tol=1e-6):
        ok = mine == ref if isinstance(ref, (bool, int)) else (mine is not None and abs(mine - ref) <= tol * max(abs(ref), 1e-12))
        print(f"{name:20} {k:20} {'MATCH ' if ok else 'DIFFERS'} ours={mine} ref={ref}")
    print(name, "as stored closed", o.get("closed"), "| welded", json.dumps(o.get("welded")))
    for k in ("closed", "euler_number", "components", "volume"):
        if isinstance(o.get("welded"), dict) and k in o["welded"]: o[k] = o["welded"][k]
    row("faces", o.get("faces"), len(w.faces))
    row("surface area", o.get("surface_area"), float(w.area))
    row("watertight", o.get("closed"), bool(w.is_watertight))
    row("euler number", o.get("euler_number"), int(w.euler_number))
    row("components", o.get("components"), len(w.split(only_watertight=False)))
    row("longest extent", max(o.get("dimensions", [0])), float(max(w.extents)), 1e-5)
    row("hull volume", o.get("convex_hull_volume"), float(w.convex_hull.volume), 1e-4)
    if w.is_watertight:
        row("volume", o.get("volume"), float(w.volume), 1e-6)
