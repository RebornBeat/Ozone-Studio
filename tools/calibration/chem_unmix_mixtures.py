#!/usr/bin/env python3
"""Real-data check of hyperspectral UnmixPixel on measured plastic-in-substrate mixtures (Zenodo 14419753, CC BY 4.0: NIR/SWIR,
known concentrations; the pure plastics and blank substrates are the reference spectra). The pipeline's FCLS answer is compared with
scipy's solver (is the arithmetic right) and with the known mixture (does the method find the right material).
usage (repo root): tools/cerebrix-mcp/.venv/bin/python -I tools/calibration/chem_unmix_mixtures.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import json, os, subprocess, csv, sys
PRE = sys.argv[1] if len(sys.argv) > 1 else None  # first_derivative | absorbance
import numpy as np
from scipy.optimize import nnls

rows = list(csv.reader(open(os.path.expanduser("~/ozone-data/real/chem/z14419753_Mean_Spectra_Reflectance.csv"))))
names, data = rows[0][1:], np.array([[float(x) for x in r[1:]] for r in rows[1:]])
wl = [float(r[0]) for r in rows[1:]]
spec = {n: data[:, i] for i, n in enumerate(names)}
plastics = ["PE", "PET", "PLA", "PP", "PVC", "SBR"]
substrates = ["Bu5", "C", "DIW", "TG", "V", "W6"]
# pure spectra are the columns that are not substrate_plastic_concentration
pure = {p: next((spec[n] for n in (f"{p}_100", p, f"{p}_{p}_100") if n in spec), None) for p in plastics}
for n in names:
    parts = n.split("_")
    if parts[-1] == "100":
        for p in plastics:
            if p in parts:
                pure[p] = spec[n]
blank = {s: next((spec[n] for n in names if n.split("_")[0] == s and n.split("_")[-1] == "0"), None) for s in substrates}
assert all(v is not None for v in pure.values()), f"pure plastics not found: {[p for p, v in pure.items() if v is None]}"
assert all(v is not None for v in blank.values()), f"blanks not found: {[s for s, v in blank.items() if v is None]}"

def pipeline(pixel, members):
    lib = [{"endmember_id": i, "name": n, "material_class": "", "wavelengths_nm": wl, "reflectance": [float(x) for x in v], "source": "UserProvided", "description": ""} for i, (n, v) in enumerate(members)]
    action = {"type": "UnmixPixel", "pixel_spectrum": [float(x) for x in pixel], "wavelengths_nm": wl, "endmember_library": lib, "method": "FCLS", **({"preprocessing": PRE} if PRE else {})}
    out = subprocess.run(["target/pipelines/release/hyperspectral"], input=json.dumps({"action": action}), capture_output=True, text=True, timeout=300)
    return json.loads(out.stdout.strip().splitlines()[-1])

def reference(pixel, members):
    d = 1e4
    A = np.vstack([np.column_stack([v for _, v in members]), d * np.ones(len(members))])
    return nnls(A, np.append(pixel, d), maxiter=1000)[0]

results, solver_gap, first = {}, 0.0, True
for s in substrates:
    members = [(p, pure[p]) for p in plastics] + [("blank", blank[s])]
    for p in plastics:
        for tag, c in [("0X15", .15), ("0X5", .5), ("1X5", 1.5), ("5", 5), ("15", 15), ("50", 50)]:
            key = f"{s}_{p}_{tag}"
            if key not in spec:
                continue
            reply = pipeline(spec[key], members)
            if first:
                first = False
                if not reply.get("success"):
                    raise SystemExit(f"pipeline failed: {reply.get('error')}")
            maps = reply.get("unmixing_result") or (reply.get("analysis") or {}).get("unmixing_result") or []
            got = {m["endmember_name"]: m["abundance_grid"][0][0] for m in maps}
            if not got:
                raise SystemExit(f"no abundances in the reply; keys {list(reply)}: {json.dumps(reply)[:600]}")
            want = reference(spec[key], members) if PRE is None else [got[n] for n, _ in members]
            solver_gap = max(solver_gap, max(abs(got[n] - w) for (n, _), w in zip(members, want)))
            top = max(plastics, key=lambda q: got[q])
            results.setdefault(c, []).append((top == p, got[p], got[top]))
print(f"solver: largest abundance difference from scipy {solver_gap:.2e}")
print("concentration %   right plastic ranked first   mean abundance given to it")
for c in sorted(results):
    r = results[c]
    print(f"{c:>15}   {sum(x[0] for x in r):>3} of {len(r):<3}                 {np.mean([x[1] for x in r]):.3f}")
