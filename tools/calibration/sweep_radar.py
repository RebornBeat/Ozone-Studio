#!/usr/bin/env python3
"""Modality sweep 10: raw 60 GHz FMCW captures (IWR6843AOP + DCA1000) against the finger-pulse reference recorded at the same time.
usage (repo root): python3 -I tools/calibration/sweep_radar.py"""
import datetime, glob, json, os, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run

z = zipfile.ZipFile(f"{R}/radar/reference_set1.zip")
rows = z.read("set1/reference/S1-REF2_2026-10-07/Pulse.txt").decode("latin1").split("Data:")[1].split()
ref = []
for i in range(0, len(rows) - 1, 2):
    h, m, s = rows[i].rstrip(";").split(":"); v = float(rows[i + 1])
    ref.append((int(h) * 3600 + int(m) * 60 + float(s.replace(",", ".")), v))

for path in sorted(glob.glob(f"{R}/radar/raw/set1/*_Raw_0.bin")):
    stem = os.path.basename(path)[:-len("_Raw_0.bin")]
    meta = json.load(open(path.replace("_Raw_0.bin", "_acquisition.json")))
    utc = datetime.datetime.fromisoformat(meta["timing"]["radar_start_utc"].replace("Z", "+00:00"))
    start = (utc + datetime.timedelta(hours=2)).time(); t0 = start.hour * 3600 + start.minute * 60 + start.second + start.microsecond / 1e6   # reference clock: local, UTC+2
    r = run("radar", {"type": "Analyze", "data": {"RawIQFile": {"file_path": path, "sample_rate_hz": 2.6e6, "carrier_freq_hz": 62.3e9, "channels": 4,
        "frame": {"samples_per_chirp": 80, "chirps_per_frame": 4, "frame_period_s": 0.01, "chirp_slope_hz_per_s": 97.44063e12}}},
        "extract_targets": False, "extract_weather": False, "extract_velocity": False, "extract_sar": False, "extract_polarimetry": False})
    if not r.get("success"):
        print(stem, r.get("error")); continue
    v = r["analysis"]["vital_signs"]
    def ref_median(a, b):
        x = sorted(val for t, val in ref if a <= t < b and val > 0); return x[len(x) // 2] if x else None
    errors = [abs(rate - m) for c, rate in v["pulse_windows"] if (m := ref_median(t0 + c - 15, t0 + c + 15))]
    errors.sort()
    b = sorted(x[1] for x in v["breathing_windows"])
    print(f"{stem}: subject at {v['subject_range_m']:.2f} m | breathing median {v['breathing_per_min']:.1f}/min (windows {b[0]:.1f}..{b[-1]:.1f}) | pulse median {v['pulse_per_min']:.1f} vs reference {ref_median(t0, t0 + v['duration_s'])} /min | per 30 s window: median error {errors[len(errors)//2]:.1f}, within 5/min {sum(e <= 5 for e in errors)} of {len(errors)}")
