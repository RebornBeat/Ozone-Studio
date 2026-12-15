#!/usr/bin/env python3
"""Sound: the native event detector against human whistle contours (DOLPHINFREE, icListen minutes) and on the class-labelled clips.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_sound.py"""
import glob, json, os, sys, collections
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run

A = f"{R}/animal/"
def analyze(path, kind, tonal=False):
    src = {"HydrophoneFile": {"file_path": path, "hydrophone_sensitivity_dbv_upa": 0.0, "depth_m": 0.0}} if kind == "hydrophone" else {"AudioFile": {"file_path": path, "channel": "Mono"}}
    return run("sound", {"type": "Analyze", "data": src, "detect_vocalizations": tonal, "identify_species": False, "decompose_units": False, "reconstruct_scene": False, "extract_signatures": False})

for stem in ("SCW1807_20200713_064500", "SCW6070_20210709_113600", "SCW6070_20210709_113700"):   # SCW1807 is the whole minute; the others are short in the archive
    ann = json.load(open(f"{A}dolphin/whistles/{stem}-contours.json"))
    r = analyze(f"{A}dolphin/{stem}.wav", "hydrophone", True)
    if not r.get("success"): print(stem, r.get("error")); continue
    a = r["analysis"]; ev = a.get("events") or a.get("sound_events") or []
    print(f"{stem}: {a['recording_duration_sec']:.1f} s at {a['sample_rate_hz']} Hz | events {len(ev)} | annotated whistles {len(ann)}")
    for k, pts in ann.items():
        t0, t1 = pts[0][0], pts[-1][0]; f = [p[1] for p in pts]
        over = [e for e in ev if e["start_sec"] < t1 and e["end_sec"] > t0 and e["freq_min_hz"] < max(f) and e["freq_max_hz"] > min(f)]
        covered = sum(max(0, min(e["end_sec"], t1) - max(e["start_sec"], t0)) for e in over)
        print(f"   whistle {k}: {t0:.2f}-{t1:.2f} s, {min(f)/1000:.1f}-{max(f)/1000:.1f} kHz | overlapping events {len(over)} covering {100*min(covered/(t1-t0),1):.0f}% of it; widths {[round(e['end_sec']-e['start_sec'],3) for e in over][:5]}")
def score(a, ann):
    C = a.get("tonal_contours") or []; used = set(); out = []
    for k, pts in ann.items():
        t = np.array([p[0] for p in pts]); f = np.array([p[1] for p in pts])
        grid = np.arange(t[0], t[-1], 0.005); hit = np.full(len(grid), np.nan)
        for i, c in enumerate(C):
            ct = np.array([p[0] for p in c["points"]]); cf = np.array([p[1] for p in c["points"]])
            m = (grid >= ct[0]) & (grid <= ct[-1])
            if not m.any(): continue
            d = np.abs(np.interp(grid[m], ct, cf) - np.interp(grid[m], t, f)); idx = np.where(m)[0][d < 500]
            if len(idx): used.add(i); hit[idx] = np.fmin(hit[idx], d[d < 500])
        cov = np.mean(~np.isnan(hit)); med = np.nanmedian(hit) if cov else None
        out.append(f"   whistle {k}: tonal contour follows it for {100*cov:.0f}% of its length, median frequency difference {med if med is None else round(float(med))} Hz (within 500 Hz)")
    for l in out: print(l)
    print(f"   contours {len(C)} | on an annotated whistle {len(used)} | elsewhere {len(C)-len(used)} (not annotated: not necessarily wrong)")

for stem in ("SCW1807_20200713_064500", "SCW6070_20210709_113600", "SCW6070_20210709_113700"):   # SCW1807 is the whole minute; the others are short in the archive
    r = analyze(f"{A}dolphin/{stem}.wav", "hydrophone", True)
    if r.get("success"): print(stem); score(r["analysis"], json.load(open(f"{A}dolphin/whistles/{stem}-contours.json")))

rows = [json.loads(l) for m in glob.glob(f"{A}manifest_*.jsonl") for l in open(m)]
stat = collections.Counter(); none = []
for row in rows:
    r = analyze(row["path"], "audio")
    if not r.get("success"): stat["unreadable"] += 1; none.append((row["class"], os.path.basename(row["path"]), str(r.get("error"))[:80])); continue
    ev = r["analysis"].get("events") or r["analysis"].get("sound_events") or []
    stat["read"] += 1; stat["with events" if ev else "no event"] += 1
    if not ev: none.append((row["class"], os.path.basename(row["path"]), f"{r['analysis']['recording_duration_sec']:.1f} s"))
print("class-labelled clips:", dict(stat), "| without events / unreadable:", none)
