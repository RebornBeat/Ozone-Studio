#!/usr/bin/env python3
"""Measured per-signal properties (duration, flatness, AM index, FM deviation) on the held SigMF captures: the strongest signals of each, and the time the run took.
usage (repo root): python3 -I tools/calibration/sweep_em_features.py"""
import glob, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
R = os.path.expanduser("~/ozone-data/real")
for m in sorted(glob.glob(R + "/**/*.sigmf-meta", recursive=True)):
    t = time.time(); r = run("electromagnetic", {"type": "AnalyzeSigMF", "meta_path": m, "threshold_db": 20.0}); s = r.get("detected_signals") or []
    if not s: print(os.path.basename(m)[:44], "signals 0", str(r.get("error"))[:80]); continue
    top = sorted(s, key=lambda x: -x["snr_db"])[:1][0]; f = top["features"]; rd = lambda v: None if v is None else round(v, 3)
    print(f"{os.path.basename(m)[:44]:44} signals {len(s):5} {time.time()-t:5.1f}s | strongest: bw {top['bandwidth_hz']:.0f} Hz dur {rd(top['duration_sec'])} s flat {rd(f['spectral_flatness'])} am {rd(f['am_index'])} fm {rd(f['fm_deviation_hz'])}", flush=True)
