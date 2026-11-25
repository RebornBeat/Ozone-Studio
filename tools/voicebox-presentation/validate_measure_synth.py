#!/usr/bin/env python3
"""Y17 (written 2026-11-25): STANDING VALIDATION of the audio engine's `Measure` formants against synthetic vowels with KNOWN formants, through the real code path (WAV → Measure). Source = a REALISTIC glottal source (impulse train through two real poles ≈ −12 dB/oct,
then radiation = first difference), NOT a bare impulse train: a flat-spectrum source defeats the pre-emphasis the estimator uses for real voices and reports a false F1 bias (found 2026-11-25: +17…31 % on a flat source vs 3.9 % mean on the realistic one). Grid: male/female F0 × high/mid/low vowels incl. close back pairs.
Gate: mean |F1 error| <= 8 %, mean |F2 error| <= 5 %, F3 <= 8 %. Usage: validate_measure_synth.py [out.json]"""
import json, os, subprocess, sys, wave
import numpy as np
sr = 16000; BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"); D = os.path.expanduser("~/ozone-data/voicebox/synth_check"); os.makedirs(D, exist_ok=True)
def res(x, f, bw):
    r = np.exp(-np.pi * bw / sr); th = 2 * np.pi * f / sr; a1, a2 = 2 * r * np.cos(th), -r * r; y = np.zeros_like(x)
    for i in range(len(x)): y[i] = x[i] + a1 * (y[i - 1] if i >= 1 else 0) + a2 * (y[i - 2] if i >= 2 else 0)
    return y
def vowel(f0, F, dur=0.4):
    n = int(sr * dur); src = np.zeros(n); src[::int(sr / f0)] = 1.0; y = src
    for _ in range(2):
        z = np.zeros_like(y)
        for i in range(len(y)): z[i] = y[i] + 0.97 * (z[i - 1] if i >= 1 else 0)
        y = z
    y = np.concatenate([[0], np.diff(y)])
    for f, bw in zip(F, [80, 110, 150, 200, 250]): y = res(y, f, bw)
    return (y / np.max(np.abs(y)) * 0.5).astype(np.float32)
CASES = {"IY m": (120, [270, 2290, 3010]), "IH m": (120, [390, 1990, 2550]), "EH m": (120, [530, 1840, 2480]), "AE m": (120, [660, 1720, 2410]), "AA m": (120, [730, 1090, 2440]), "AO m": (120, [570, 840, 2410]), "UH m": (120, [440, 1020, 2240]), "UW m": (120, [300, 870, 2240]),
         "IY f": (210, [310, 2790, 3310]), "EH f": (210, [610, 2330, 2990]), "AA f": (210, [850, 1220, 2810]), "AO f": (210, [590, 920, 2710]), "UW f": (210, [370, 950, 2670]), "UH f": (210, [470, 1160, 2680])}
rows = []
for name, (f0, F) in CASES.items():
    x = vowel(f0, F); p = f"{D}/{name.replace(' ', '_')}.wav"
    w = wave.open(p, "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(sr); w.writeframes((x * 32767).astype(np.int16).tobytes()); w.close()
    r = subprocess.run([BIN], input=json.dumps({"action": {"type": "Measure", "items": [{"id": "s", "audio_path": p, "spans": [{"label": name, "start_ms": 50, "end_ms": 350}]}]}}), capture_output=True, text=True)
    m = json.loads(r.stdout)["result"]["metadata"]["items"][0]["spans"][0]
    est = [m.get("f1_hz"), m.get("f2_hz"), m.get("f3_hz")]; err = [None if e is None else round((e - t) / t * 100, 1) for e, t in zip(est, F)]
    rows.append({"case": name, "true": F, "measured": est, "err_pct": err}); print(f"{name:6s} true {F} measured {[None if e is None else round(e) for e in est]} err% {err}")
def mean_abs(i): v = [abs(r["err_pct"][i]) for r in rows if r["err_pct"][i] is not None]; return sum(v) / len(v)
res_ = {"mean_abs_err_pct": {"F1": round(mean_abs(0), 2), "F2": round(mean_abs(1), 2), "F3": round(mean_abs(2), 2)}, "rows": rows}; res_["pass"] = res_["mean_abs_err_pct"]["F1"] <= 8 and res_["mean_abs_err_pct"]["F2"] <= 5 and res_["mean_abs_err_pct"]["F3"] <= 8
print(json.dumps({k: res_[k] for k in ("mean_abs_err_pct", "pass")}))
if len(sys.argv) > 1: json.dump(res_, open(os.path.expanduser(sys.argv[1]), "w"), indent=1)
sys.exit(0 if res_["pass"] else 1)
