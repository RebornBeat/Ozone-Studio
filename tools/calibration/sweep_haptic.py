#!/usr/bin/env python3
"""Modality sweep 9: force / torque CSV (UCI robot execution failures, counts as published) against numpy.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_haptic.py"""
import io, os, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np

z = zipfile.ZipFile(f"{R}/haptic/uci_robot_force_torque.zip")
names = [n for n in z.namelist() if n.startswith("robot/") and n.endswith(".data")] or [n for n in z.namelist() if n.endswith(".data") and "html" not in n]
os.makedirs("/tmp/ozone-sweep", exist_ok=True)
checked = bad = trials = 0
for member in sorted(names):
    blocks, cur = [], []
    for line in z.read(member).decode("latin1").splitlines():
        cells = line.split()
        if len(cells) == 6: cur.append([float(c) for c in cells])
        elif cur: blocks.append(cur); cur = []
    if cur: blocks.append(cur)
    for b in blocks:
        a = np.array(b); trials += 1
        p = "/tmp/ozone-sweep/ft.csv"; open(p, "w").write("fx,fy,fz,tx,ty,tz\n" + "\n".join(",".join(f"{v:g}" for v in row) for row in a))
        if trials % 9: continue          # every ninth trial through the pipeline
        r = run("haptic", {"type": "Analyze", "data": {"ForceTorqueFile": {"file_path": p, "format": "CSV", "sensor_model": "", "sample_rate_hz": 1.0 / 0.021, "gravity_compensation": False}}, "extract_contact_events": False, "extract_texture": False, "extract_force_profiles": False, "extract_vibration": False, "classify_material": False, "judge": False})
        if not r.get("success"): print(member, r.get("error")); bad += 1; continue
        x = r["analysis"]; checked += 1
        f = np.linalg.norm(a[:, :3], axis=1)
        ok = len(x["ft_sequence"]) == len(a) and abs(x["peak_force_n"] - f.max()) < 1e-3 * max(1, f.max()) and abs(x["mean_total_force_n"] - f.mean()) < 1e-3 * max(1, f.mean()) and abs(x["mean_normal_force_n"] - a[:, 2].mean()) < 1e-3 * max(1, abs(a[:, 2].mean())) and abs(x["peak_torque_nm"] - np.linalg.norm(a[:, 3:], axis=1).max()) < 1e-2
        bad += not ok
print(f"files {len(names)} | trials {trials} | checked {checked} | differing {bad}")
