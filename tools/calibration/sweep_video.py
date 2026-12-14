#!/usr/bin/env python3
"""Video transitions against ffmpeg's own scene score. usage (repo root): python3 -I tools/calibration/sweep_video.py"""
import collections, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
p = f"{R}/video/sintel_trailer-480p.mp4"
r = run("video", {"type": "MeasureFile", "path": p, "items": []})["result"]
T = r["transitions"]
print("transitions", len(T), dict(collections.Counter(t["kind"] for t in T)), "| frames above threshold", sum(d > r["boundary_threshold"] for d in r["pair_distances"]))
for th in (0.1, 0.3):
    q = subprocess.run(["ffmpeg", "-nostats", "-i", p, "-vf", f"select='gt(scene,{th})',showinfo", "-an", "-f", "null", "-"], capture_output=True, text=True)
    ref = [float(m) for m in re.findall(r"pts_time:([\d.]+)", q.stderr)]
    inside = sum(any(t["start_s"] - 0.05 <= x <= t["end_s"] + 0.05 for t in T) for x in ref)
    cut = sum(any(t["kind"] == "cut" and abs(t["peak_s"] - x) <= 0.05 for t in T) for x in ref)
    print(f"ffmpeg scene>{th}: {len(ref)} cuts | inside one of our transitions {inside} | marked `cut` by us {cut}")
