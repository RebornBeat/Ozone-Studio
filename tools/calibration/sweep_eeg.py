#!/usr/bin/env python3
"""Modality sweep 7: EEG band power on PhysioNet EDF against mne (reading) + scipy (Welch with the same settings).
usage (repo root): tools/cerebrix-mcp/.venv/bin/python -I tools/calibration/sweep_eeg.py"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, mne
from scipy.signal import welch

path = f"{R}/bci/eegmmidb_S001R04.edf"
raw = mne.io.read_raw_edf(path, verbose="error"); x = raw.get_data() * 1e6; fs = raw.info["sfreq"]
r = run("eeg", {"type": "Analyze", "eeg_data": {"FilePath": path}})
a = r["result"]; a = a.get("analysis") or a.get("recording") or a
ch = a.get("channels") or []
print("success", r.get("success"), r.get("error"), "| channels", len(ch), x.shape[0], "| fs", a.get("sample_rate"), fs, "| samples", a.get("num_samples"), x.shape[1], "| events", len(a.get("events") or []), len(raw.annotations))
names = [c.strip(".").capitalize() for c in raw.ch_names]
edges = {"Delta": (0.5, 4), "Theta": (4, 8), "Alpha": (8, 13), "Beta": (13, 30), "Gamma": (30, 100)}
seg = 128; worst = 0.0; sums = []; per = {}
chunk = int(60 * fs)
for i, n in enumerate(names):
    psd = []; weight = []
    for s in range(0, x.shape[1], chunk):
        part = x[i, s:s + chunk]
        if len(part) < seg * 3 // 2: continue
        f, p = welch(part, fs, window=np.hanning(seg), noverlap=seg // 2, detrend="constant")
        psd.append(p); weight.append((len(part) - seg) // (seg // 2) + 1)
    p = np.average(psd, axis=0, weights=weight); per[n] = {k: p[(f >= lo) & (f < hi)].sum() * (f[1] - f[0]) for k, (lo, hi) in edges.items()}
for bp in a.get("band_powers") or []:
    n = bp["channel"].strip(".").capitalize()
    if n not in per: continue
    k = bp["band"]["name"] if isinstance(bp["band"], dict) else bp["band"]
    k = str(k).capitalize()
    if k in per[n]:
        worst = max(worst, abs(bp["absolute_power"] - per[n][k]) / per[n][k])
        sums.append((n, bp["relative_power"]))
tot = {}
for n, v in sums: tot[n] = tot.get(n, 0) + v
print("band powers", len(a.get("band_powers") or []), "| worst relative difference from scipy", f"{worst:.2e}", "| relative powers per channel add to", f"{min(tot.values()):.2f} .. {max(tot.values()):.2f} %")
print(str((a.get('band_powers') or [None])[0])[:300])
