#!/usr/bin/env python3
"""Thermal against an independent FLIR reader (flyr), which applies emissivity and the atmosphere itself.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_thermal_flyr.py [folder of FLIR JPEGs ...]"""
import glob, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, flyr

folders = sys.argv[1:] or [f"{R}/thermal/camera"]   # camera originals: the ResearchIR re-saves are little-endian, which flyr cannot read
files = sorted(f for d in folders for f in glob.glob(f"{d}/**/*.jp*g", recursive=True))
worst = []; unread = {}
for p in files:
    try: ref = flyr.unpack(p).kelvin
    except Exception as e:
        unread.setdefault("reference: " + str(e)[:60], []).append(os.path.basename(p)); continue
    r = run("thermal", {"type": "Analyze", "data": {"FLIRRadiometric": {"file_path": p, "extract_embedded_metadata": True}}, "detect_hotspots": False, "detect_coldspots": False, "compute_gradients": False, "classify_materials": False, "detect_anomalies": False})
    if not r.get("success"):
        unread.setdefault("ours: " + str(r.get("error")).split(": ", 1)[-1][:60], []).append(os.path.basename(p)); continue
    a = r["analysis"]
    d = max(abs(a["min_temp_k"] - ref.min()), abs(a["max_temp_k"] - ref.max()), abs(a["mean_temp_k"] - ref.mean()), abs(a["median_temp_k"] - np.median(ref)))
    worst.append((d, os.path.basename(p), f"{a['width_pixels']}x{a['height_pixels']}", ref.shape))
print(f"{len(files)} files | compared {len(worst)}")
if worst:
    worst.sort(); print(f"largest min / mean / median / max difference: median {worst[len(worst)//2][0]:.4f} K, worst {worst[-1][0]:.4f} K {worst[-1][1:]}")
for k, v in unread.items(): print(len(v), k, v[:3])
