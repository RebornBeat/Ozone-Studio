#!/usr/bin/env python3
"""The native CAD reader/integrator against OpenCASCADE on real files. References come from tools/calibration/cad_reference_opencascade.py (run with
~/ozone-data/refenv), which leaves <file>.occ.json beside each file. usage (repo root): python3 -I tools/calibration/cad_vs_opencascade.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import json, os, subprocess, sys

DIR = os.path.expanduser("~/ozone-data/real/cad")
BIN = "target/pipelines/release/CAD"
FILES = ["608ZZ_Ball_Bearing.step", "occt_screw.step", "occt_linkrods.step",
         "608ZZ_Ball_Bearing_brep.iges", "occt_screw_brep.iges", "occt_linkrods_brep.iges"]
bad = 0
for name in FILES:
    path = f"{DIR}/{name}"
    ref_file = path + ".occ.json"
    kind = "STEP" if name.endswith(".step") else "IGES"
    action = {"type": "AnalyzeFile", "data": {kind: {"file_path": path}}, "extract_features": False, "extract_assembly": False, "extract_tolerances": False}
    out = subprocess.run([BIN, "--input", json.dumps({"action": action})], capture_output=True, text=True, timeout=900, env={**os.environ, "OZONE_ZSEI_DATA_DIR": "/nonexistent"})
    reply = json.loads(out.stdout.strip().splitlines()[-1])
    analysis = reply.get("analysis") or {}
    bodies = analysis.get("bodies") or []
    if not bodies or not os.path.exists(ref_file):
        print(f"{name}: NO RESULT ({reply.get('error') or [n for n in analysis.get('processing_notes', []) if 'no volume' in n]})"); bad += 1; continue
    ref = json.load(open(ref_file))
    mine, want = bodies[0], ref["solids"][0]
    span = want["volume"] ** (1 / 3)
    rows = [("volume", abs(mine["volume_mm3"] - want["volume"]) / want["volume"]),
            ("area", abs(mine["surface_area_mm2"] - want["area"]) / want["area"]),
            ("centroid", max(abs(a - b) for a, b in zip(mine["centroid_mm"], want["centroid"])) / span)]
    areas = sorted(f["area_mm2"] or 0 for f in analysis.get("faces", []))
    ref_areas = sorted(f["area"] for f in ref["faces"])
    rows.append(("face areas", max((abs(a - b) / max(b, 1e-9) for a, b in zip(areas, ref_areas)), default=1) if len(areas) == len(ref_areas) else 1))
    worst = max(v for _, v in rows)
    bad += worst > 1e-4
    print(f"{name}: " + ", ".join(f"{k} {v:.1e}" for k, v in rows) + ("" if worst <= 1e-4 else "   <-- DIFFERS"))
print(f"{len(FILES) - bad} of {len(FILES)} match within 1e-4")
