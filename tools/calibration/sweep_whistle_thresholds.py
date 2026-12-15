#!/usr/bin/env python3
"""Whistle tracker thresholds against the human contours of the whole annotated minute (SCW1807_20200713_064500): for each (SNR, minimum duration) the
number of annotated whistles followed for at least half of their length, the contours kept, and how many of them lie on an annotated whistle.
usage (repo root): ~/ozone-data/refenv/bin/python tools/calibration/sweep_whistle_thresholds.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np
A = f"{R}/animal/"; stem = "SCW1807_20200713_064500"
ann = json.load(open(f"{A}dolphin/whistles/{stem}-contours.json"))
def score(C):
    follow = []; used = set()
    for k, pts in ann.items():
        t = np.array([p[0] for p in pts]); f = np.array([p[1] for p in pts]); hit = np.zeros(len(t), bool)
        for i, c in enumerate(C):
            ct = np.array([p[0] for p in c["points"]]); cf = np.array([p[1] for p in c["points"]])
            if ct[-1] < t[0] or ct[0] > t[-1]: continue
            near = np.abs(np.interp(t, ct, cf, left=np.nan, right=np.nan) - f) <= 500
            if near.any(): hit |= near; used.add(i)
        follow.append(hit.mean())
    return sum(x >= 0.5 for x in follow), len(follow), len(used)
import itertools
BAND = (0.0, 30000.0)          # the whistle band of the animal sought (here a bottlenose dolphin): a setting, stated in the result
for snr, dur in itertools.product((12, 15, 18), (0.08, 0.15)):
    if True:
        r = run("sound", {"type": "Analyze", "data": {"AudioFile": {"file_path": f"{A}dolphin/{stem}.wav", "channel": "Mix"}}, "detect_vocalizations": True, "identify_species": False, "decompose_units": False, "reconstruct_scene": False, "extract_signatures": False, "tonal_snr_db": float(snr), "tonal_min_duration_s": dur, "tonal_band_hz": list(BAND)})
        C = r["analysis"]["tonal_contours"]; got, n, used = score(C)
        print(f"band {BAND[0]/1e3:.0f}-{BAND[1]/1e3:.0f} kHz, SNR {snr:2} dB, min {dur:4} s | contours {len(C):6} | annotated whistles followed >= half: {got}/{n} | contours on an annotated whistle {used} ({100*used/max(len(C),1):.1f} % of kept)", flush=True)
