#!/usr/bin/env python3
"""Y17 INSTRUMENT CALIBRATION GRID (written 2026-11-26; EDITED, not run). Extends the standing 14-vowel check (validate_measure_synth.py)
to a GROUND-TRUTH GRID through the SAME code path (WAV -> audio `Measure`): every combination of
  F1 250..950 Hz (step 50) x F2 700..2900 Hz (step 150; only F2 >= F1 + 200) x F0 {100, 120, 150, 180, 210, 250} Hz x bandwidth scale {0.75, 1, 1.5},
F3 = max(F2 + 600, 2400) (capped at 3700; F3 is not swept), with the REALISTIC source of the standing check (pulse train, two leaky
integrators = glottal roll-off, first difference = radiation) — a flat source defeats the estimator's pre-emphasis (the 2026-11-25 artefact).
ALL cases are measured (no sampling) in ONE batched Measure call. Output (JSON):
  cells[(F1 band, F0)] = {n, F1/F2/F3: {mean_signed_pct, mean_abs_pct, max_abs_pct, sd_pct}, none_count}   (the uncertainty per cell)
  overall + gate (Y17: F1 within 8 %, F2 within 5 % mean |error|) + every raw row.
(b) estimator changes and (c) a monotone correction are DECIDED on this table (operator); no correction is applied here. Fits carry this
table's path + sha256 in their provenance (fit_phone_acoustics.py reads OZONE_MEASURE_CALIBRATION / the default path below).
Usage: calibrate_measure_grid.py [out.json]   (default ~/ozone-data/voicebox/measure_calibration_grid.json)"""
import hashlib, json, math, os, subprocess, sys, wave
import numpy as np

sr = 16000
BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio")
D = os.path.expanduser("~/ozone-data/voicebox/synth_grid"); os.makedirs(D, exist_ok=True)
OUT = os.path.expanduser(sys.argv[1] if len(sys.argv) > 1 else "~/ozone-data/voicebox/measure_calibration_grid.json")
BASE_BW = [80, 110, 150]

def res(x, f, bw):
    r = math.exp(-math.pi * bw / sr); th = 2 * math.pi * f / sr; a1, a2 = 2 * r * math.cos(th), -r * r
    y = np.zeros_like(x)
    for i in range(len(x)): y[i] = x[i] + a1 * (y[i - 1] if i >= 1 else 0) + a2 * (y[i - 2] if i >= 2 else 0)
    return y

def vowel(f0, F, bws, dur=0.4):
    n = int(sr * dur); src = np.zeros(n); src[::int(sr / f0)] = 1.0; y = src
    for _ in range(2):
        z = np.zeros_like(y)
        for i in range(len(y)): z[i] = y[i] + 0.97 * (z[i - 1] if i >= 1 else 0)
        y = z
    y = np.concatenate([[0], np.diff(y)])
    for f, bw in zip(F, bws): y = res(y, f, bw)
    return (y / np.max(np.abs(y)) * 0.5).astype(np.float32)

cases = []
for f1 in range(250, 951, 50):
    for f2 in range(700, 2901, 150):
        if f2 < f1 + 200: continue
        f3 = min(max(f2 + 600, 2400), 3700)
        for f0 in (100, 120, 150, 180, 210, 250):
            for s in (0.75, 1.0, 1.5):
                cases.append({"F": [f1, f2, f3], "f0": f0, "bw_scale": s})
items = []
for k, c in enumerate(cases):
    p = f"{D}/c{k:05d}.wav"
    if not os.path.exists(p):
        x = vowel(c["f0"], c["F"], [b * c["bw_scale"] for b in BASE_BW])
        w = wave.open(p, "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(sr); w.writeframes((x * 32767).astype(np.int16).tobytes()); w.close()
    items.append({"id": f"c{k}", "audio_path": p, "spans": [{"label": f"c{k}", "start_ms": 50, "end_ms": 350}]})
r = subprocess.run([BIN], input=json.dumps({"action": {"type": "Measure", "items": items}}), capture_output=True, text=True)
if r.returncode != 0: sys.exit(f"Measure failed: {r.stderr[:2000]}")
got = {it["id"]: it["spans"][0] for it in json.loads(r.stdout)["result"]["metadata"]["items"]}
rows = []
for k, c in enumerate(cases):
    m = got.get(f"c{k}", {}); est = [m.get("f1_hz"), m.get("f2_hz"), m.get("f3_hz")]
    rows.append({**c, "measured": est, "err_pct": [None if e is None else (e - t) / t * 100 for e, t in zip(est, c["F"])]})

def stats(v):
    v = [x for x in v if x is not None]
    if not v: return None
    mu = sum(v) / len(v); return {"mean_signed_pct": round(mu, 2), "mean_abs_pct": round(sum(abs(x) for x in v) / len(v), 2), "max_abs_pct": round(max(abs(x) for x in v), 2),
                                  "sd_pct": round((sum((x - mu) ** 2 for x in v) / len(v)) ** 0.5, 2), "n": len(v)}
cells = {}
for r_ in rows:
    band = f"{(r_['F'][0] // 100) * 100}-{(r_['F'][0] // 100) * 100 + 99}"; key = f"F1 {band} | F0 {r_['f0']}"
    cells.setdefault(key, []).append(r_)
table = {k: {"n": len(v), "none_count": sum(1 for x in v if None in x["measured"]),
             "F1": stats([x["err_pct"][0] for x in v]), "F2": stats([x["err_pct"][1] for x in v]), "F3": stats([x["err_pct"][2] for x in v])} for k, v in sorted(cells.items())}
overall = {f"F{i + 1}": stats([x["err_pct"][i] for x in rows]) for i in range(3)}
gate = {"F1_mean_abs_le_8": overall["F1"] is not None and overall["F1"]["mean_abs_pct"] <= 8, "F2_mean_abs_le_5": overall["F2"] is not None and overall["F2"]["mean_abs_pct"] <= 5}
res_ = {"cases": len(cases), "source": "pulse train + 2 leaky integrators (0.97) + first difference (radiation); formant resonators F1..F3", "sr": sr,
        "grid": {"F1": "250..950 step 50", "F2": "700..2900 step 150 (F2 >= F1+200)", "F3": "max(F2+600, 2400) capped 3700", "F0": [100, 120, 150, 180, 210, 250], "bw_scale": [0.75, 1, 1.5], "base_bw": BASE_BW},
        "overall": overall, "gate": gate, "cells": table, "rows": rows}
os.makedirs(os.path.dirname(OUT), exist_ok=True); json.dump(res_, open(OUT, "w"), indent=1)
print(json.dumps({"cases": len(cases), "overall": overall, "gate": gate, "out": OUT, "sha256": hashlib.sha256(open(OUT, "rb").read()).hexdigest()}))
sys.exit(0 if all(gate.values()) else 1)
