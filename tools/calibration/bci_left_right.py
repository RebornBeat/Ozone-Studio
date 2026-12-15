#!/usr/bin/env python3
"""Real-data check of BCI DecodeMotorImagery on PhysioNet EEGMMIDB subject 1 (imagined left / right fist, runs 4, 8, 12).
Features are computed independently (mne + scipy Welch) and the RELEASE pipeline binary decides. usage (repo root):
  tools/cerebrix-mcp/.venv/bin/python -I tools/calibration/bci_left_right.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import json, os, subprocess, sys

# "lr": imagined left / right fist (runs 4, 8, 12); "ff": imagined both fists / both feet (runs 6, 10, 14)
TASK = sys.argv[1] if len(sys.argv) > 1 else "lr"
RUNS, NAMES, SITES = {"lr": (("R04", "R08", "R12"), ("Left", "Right"), ("C3", "C4")), "ff": (("R06", "R10", "R14"), ("Fists", "Feet"), ("C3", "CZ", "C4"))}[TASK]
import mne, numpy as np
from scipy.signal import welch

REAL = os.path.expanduser("~/ozone-data/real/bci")
BIN = "target/pipelines/release/BCI"
trials = []
for run in RUNS:
    raw = mne.io.read_raw_edf(f"{REAL}/eegmmidb_S001{run}.edf", preload=True, verbose="ERROR")
    sr = raw.info["sfreq"]
    name = {c.replace(".", "").upper(): c for c in raw.ch_names}
    data = raw.get_data()
    for a in raw.annotations:
        if a["description"] not in ("T1", "T2"):
            continue
        s, e = int((a["onset"] + 0.5) * sr), int((a["onset"] + 3.5) * sr)
        power = {"alpha": [], "beta": []}
        for ch in SITES:
            x = data[raw.ch_names.index(name[ch]), s:e]
            # small Laplacian: the channel minus its four neighbours, the usual motor-imagery derivation
            near = {"C3": ("FC3", "CP3", "C1", "C5"), "C4": ("FC4", "CP4", "C2", "C6"), "CZ": ("FCZ", "CPZ", "C1", "C2")}[ch]
            x = x - np.mean([data[raw.ch_names.index(name[n]), s:e] for n in near], axis=0)
            f, p = welch(x, sr, nperseg=int(sr))
            power["alpha"].append(float(np.log(p[(f >= 8) & (f <= 13)].sum())))
            power["beta"].append(float(np.log(p[(f > 13) & (f <= 30)].sum())))
        trials.append({"label": NAMES[0] if a["description"] == "T1" else NAMES[1], "features": {
            "epoch_id": len(trials), "channel_labels": list(SITES), "ersp_db": [], "csp_features": [], "power_bands": {},
            "high_gamma_power": [], "alpha_band_power": power["alpha"], "beta_band_power": power["beta"],
            "epoch_start_sec": float(a["onset"]), "epoch_duration_sec": 3.0, "trial_label": None}})

def decode(features, training):
    action = {"type": "DecodeMotorImagery", "features": features, "paradigm": "LeftRight" if TASK == "lr" else "FourClass", "decoder_type": "LDA", "target_dof": 1, "training": training}
    out = subprocess.run([BIN, "--input", json.dumps(action)], capture_output=True, text=True, timeout=120)
    reply = json.loads(out.stdout.strip().splitlines()[-1])
    if not reply.get("success"):
        raise SystemExit(f"pipeline failed: {reply.get('error')} {out.stderr[-300:]}")
    return reply["decoded_output"]["decoded_class"]

rule = sum(decode(t["features"], []) == t["label"] for t in trials) if TASK == "lr" else 0
fitted = sum(decode(t["features"], trials[:i] + trials[i + 1:]) == t["label"] for i, t in enumerate(trials))
left = sum(t["label"] == NAMES[0] for t in trials)
print(f"{NAMES[0]} / {NAMES[1]}: trials {len(trials)} ({left} {NAMES[0]}); chance = {max(left, len(trials) - left)}/{len(trials)}")
if TASK == "lr":
    print(f"C3/C4 desynchronisation rule, no training: {rule}/{len(trials)}")
print(f"fitted discriminant, leave one trial out: {fitted}/{len(trials)}")
