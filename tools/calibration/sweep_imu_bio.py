#!/usr/bin/env python3
"""Modality sweep 3: IMU (UCI HAR raw signals; numpy / scipy) and the gene regulatory network (Alon yeast; networkx).
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_imu_bio.py"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, networkx as nx
from scipy.signal import welch

q = run("biology", {"type": "ReadRegulatoryNetwork", "path": f"{R}/bio/alon_yeastinter_st.txt"})["query_result"]
E = [l.split()[:2] for l in open(f"{R}/bio/alon_yeastinter_st.txt") if l.strip()]
G = nx.DiGraph(E); H = G.copy(); H.remove_edges_from(nx.selfloop_edges(H))
n = lambda v: v if isinstance(v, int) else len(v)
print("GRN genes", n(q["genes"]), G.number_of_nodes(), "| edges", n(q["edges"]), G.number_of_edges(), "| feed-forward loops", n(q["feed_forward_loops"]), nx.triadic_census(H)["030T"])
for name in ("walking", "sitting", "standing", "laying"):
    path = f"{R}/imu/uci_{name}.csv"
    r = run("IMU", {"type": "Analyze", "data": {"CSVFile": {"file_path": path, "has_magnetometer": False, "has_barometer": False, "timestamp_col": 0, "accel_cols": [1, 2, 3], "gyro_cols": [4, 5, 6], "mag_cols": None, "accel_unit": "MetersPerSecondSquared", "gyro_unit": "RadiansPerSecond"}}, "run_fusion": True, "classify_motion": False, "detect_events": True, "estimate_trajectory": False, "compute_vibration": True})
    if not r.get("success"):
        print(name, r.get("error")); continue
    a = r["analysis"]; d = np.loadtxt(path, delimiter=",", skiprows=1)
    mag = np.linalg.norm(d[:, 1:4], axis=1); f, p = welch(mag, 50, nperseg=50, detrend="constant")
    sp = a["vibration_spectra"][0]
    print(f"{name:9} rms g {sp['grms']:.4f} vs {np.sqrt(p[:25].sum() * (f[1]-f[0])) / 9.81:.4f} | spectrum worst rel diff {np.max(np.abs(np.array(sp['psd_g2_per_hz']) - p[:25] / 9.81**2)) / (p.max() / 9.81**2):.2e}")
    print(f"{name:9} rate {a['sample_rate_hz']:.2f} | mean diff {np.abs(np.array(a['accel_mean']) - d[:,1:4].mean(0)).max():.2e} | std diff {np.abs(np.array(a['accel_std']) - d[:,1:4].std(0)).max():.2e} | peak g {a['peak_accel_g']:.3f} vs {mag.max()/9.80665:.3f} | peak Hz {sp['peak_freq_hz']:.2f} vs welch {f[np.argmax(p)]:.2f} | steps {a['step_count']} in {a['duration_sec']:.1f} s | shocks {len(a['shock_events'])}")
