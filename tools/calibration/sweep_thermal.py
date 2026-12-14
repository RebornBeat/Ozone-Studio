#!/usr/bin/env python3
"""Modality sweep 8: FLIR radiometric JPEG against the held temperature arrays and ExifTool's reading of the tags.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_thermal.py"""
import glob, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np

tags = {t["SourceFile"].split("TIDS_full_images/")[1]: t for t in json.load(open(f"{R}/thermal/tids_full/flir_tags.json"))}
for npy in sorted(glob.glob(f"{R}/thermal/tids_temps/*.npy")):
    kind, num = os.path.basename(npy)[:-4].rsplit("_", 1)
    hits = glob.glob(f"{R}/thermal/tids_full/TIDS Dataset/TIDS_full_images/{kind}/{num}.jpg")
    if not hits: continue
    r = run("thermal", {"type": "Analyze", "data": {"FLIRRadiometric": {"file_path": hits[0], "extract_embedded_metadata": True}}, "detect_hotspots": True, "detect_coldspots": True, "compute_gradients": False, "classify_materials": False, "detect_anomalies": False})
    if not r.get("success"):
        print(os.path.basename(npy), r.get("error")); continue
    a = r["analysis"]; ref = np.load(npy).astype(float) + 273.15
    c = a["calibration_constants"]; t = tags.get(f"{kind}/{num}.jpg", {})
    same = all(abs(c["planck"][k] - t[n]) <= 1e-6 * abs(t[n]) for k, n in (("r1", "PlanckR1"), ("r2", "PlanckR2"), ("b", "PlanckB"), ("o", "PlanckO"))) if t else None
    nodes = ((a.get("region_graph") or {}).get("graph") or {}).get("nodes") or []
    print(f"{kind}_{num}: {a['width_pixels']}x{a['height_pixels']} | min/mean/max K ours {a['min_temp_k']:.2f}/{a['mean_temp_k']:.2f}/{a['max_temp_k']:.2f} held {ref.min():.2f}/{ref.mean():.2f}/{ref.max():.2f} | median diff {a['median_temp_k'] - np.median(ref):+.3f} | constants = ExifTool {same} | region nodes {len(nodes)}")
