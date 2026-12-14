#!/usr/bin/env python3
"""Point-cloud readers (PCD, PLY, XYZ) against trimesh / numpy and scipy's k-d tree.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_pointcloud.py"""
import glob, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, trimesh
from scipy.spatial import cKDTree
F = f"{R}/formats/"

def pcd_ascii(p):
    lines = open(p, "rb").read().split(b"\n"); head = {}
    for i, l in enumerate(lines):
        k, *v = l.decode("latin1").split() or [""]
        head[k.upper()] = v
        if k.upper() == "DATA": break
    n = int(head["POINTS"][0])
    if head["DATA"][0] != "ascii": return n, None
    cols = [head["FIELDS"].index(a) for a in "xyz"]
    return n, np.array([[float(r.split()[c]) for c in cols] for r in lines[i + 1:] if r.strip()])

def check(path, src, n_ref, pts):
    r = run("depth", {"type": "Analyze", "data": src, "extract_surfaces": False, "extract_objects": False, "extract_normals": False, "compute_topology": False, "compute_occlusion": False})
    name = os.path.basename(path)
    if not r.get("success"): print(f"{name:24} {r.get('error')}"); return
    a = r["analysis"]; out = f"{name:24} points {a['point_count']} / {n_ref}"
    if pts is not None:
        pts = pts[np.isfinite(pts).all(1)]
        box = np.abs(np.array(a["bounding_box"]["min"] + a["bounding_box"]["max"]) - np.concatenate([pts.min(0), pts.max(0)])).max()
        d = cKDTree(pts).query(pts, k=2)[0][:, 1].mean()
        out += f" | box diff {box:.1e} | mean spacing {a['mean_point_spacing_m']:.6g} / {d:.6g}"
    print(out)

for p in sorted(glob.glob(F + "*.pcd")):
    n, pts = pcd_ascii(p); check(p, {"PCDFile": {"file_path": p, "binary": False, "has_normals": False, "has_rgb": False}}, n, pts)
for p in sorted(glob.glob(F + "*.ply")):
    m = trimesh.load(p, process=False); pts = np.asarray(m.vertices, float)
    check(p, {"PLYFile": {"file_path": p, "has_normals": False, "has_rgb": False, "is_mesh": False}}, len(pts), pts)
p = "/tmp/ozone-sweep/bunny.xyz"
pts = np.loadtxt(p); check(p, {"XYZFile": {"file_path": p, "delimiter": " ", "has_rgb": False, "has_intensity": False}}, len(pts), pts)
