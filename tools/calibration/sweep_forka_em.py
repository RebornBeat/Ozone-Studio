#!/usr/bin/env python3
"""SigMF / IQ / spectrum files against numpy (same window, padding and median-floor rule) and the sigmf library.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_forka_em.py"""
import os, re, sys, warnings, wave
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, sigmf
F = f"{R}/formats/electromagnetic/"
T = 40.0

def signals(iq, rate, centre, real):
    n = 1
    while n < len(iq): n *= 2
    w = 0.5 - 0.5 * np.cos(2 * np.pi * np.arange(len(iq)) / (len(iq) - 1))
    db = 10 * np.log10(np.abs(np.fft.fftshift(np.fft.fft(iq * w, n))) ** 2 / w.sum() ** 2 + 1e-30)
    floor = np.sort(db.astype(np.float32))[n // 2]; above = db > floor + T
    edges = np.flatnonzero(np.diff(np.concatenate(([0], above.view(np.int8), [0]))))
    out = []
    for a, b in zip(edges[::2], edges[1::2]):
        f = centre - rate / 2 + (a + np.argmax(db[a:b])) * rate / n
        # a real capture: the run's centre + half width decides, so a signal reaching 0 Hz is kept and written on the positive side
        mid = centre - rate / 2 + (a + b - 1) / 2 * rate / n
        if not real or mid + (b - a) * rate / n / 2 >= centre: out.append(centre + abs(f - centre) if real else f)
    return out

def ours(action):
    r = run("electromagnetic", action)
    if not r.get("success"): return None, r.get("error")
    return r["analysis"], None

def report(name, a, err, want, rate, bins):
    if a is None: print(name, "ours:", err); return
    got = sorted(s["peak_freq_hz"] for s in a["detected_signals"]); want = sorted(want)
    close = len(got) == len(want) and all(abs(x - y) <= rate / bins for x, y in zip(got, want))
    top = max(a["detected_signals"], key=lambda s: s["power_dbm"], default=None)
    if not close: print("   only ours", [round(x, 2) for x in got if all(abs(x - y) > rate / bins for y in want)], "| only ref", [round(y, 2) for y in want if all(abs(x - y) > rate / bins for x in got)])
    print(f"{name:34} signals ours {len(got)} ref {len(want)} | within one bin: {close} | strongest {top and top['peak_freq_hz']}")

meta = F + "sigmf_logo.sigmf-meta"
s = sigmf.sigmffile.fromfile(meta, skip_checksum=True)
raw = np.fromfile(F + "sigmf_logo.sigmf-data", "<i2").reshape(-1, 2) / 32768.0
rate = s.get_global_field("core:sample_rate")
n = 1
while n < len(raw): n *= 2
a, err = ours({"type": "AnalyzeSigMF", "meta_path": meta, "threshold_db": T})
report("SigMF ri16 x 2 channels", a, err, signals(raw[:, 0], rate, 0.0, True) + signals(raw[:, 1], rate, 0.0, True), rate, n)
# the same samples as a WAV (I = left, Q = right) and as raw int16 pairs
w = wave.open("/tmp/ozone-sweep/iq.wav", "wb"); w.setnchannels(2); w.setsampwidth(2); w.setframerate(int(rate)); w.writeframes(np.fromfile(F + "sigmf_logo.sigmf-data", "<i2").tobytes()); w.close()
np.fromfile(F + "sigmf_logo.sigmf-data", "<i2").tofile("/tmp/ozone-sweep/iq.sc16")
iq = raw[:, 0] + 1j * raw[:, 1]; want = signals(iq, rate, 100e6, False)
for name, path, fmt in (("IQ file WAV_IQ", "/tmp/ozone-sweep/iq.wav", "WAV_IQ"), ("IQ file RawBinary_SC16", "/tmp/ozone-sweep/iq.sc16", "RawBinary_SC16")):
    a, err = ours({"type": "Analyze", "data": {"IQFile": {"file_path": path, "format": fmt, "sample_rate_hz": rate, "center_freq_hz": 100e6, "gain_db": 0.0, "threshold_db": T}}, "detect_signals": True, "classify_modulations": False, "locate_emitters": False, "model_propagation": False})
    report(name, a, err, want, rate, n)
# a spectrum CSV of the first 8192 complex samples
x = iq[:8192]; win = np.hanning(8192); db = 10 * np.log10(np.abs(np.fft.fftshift(np.fft.fft(x * win))) ** 2 / win.sum() ** 2 + 1e-30); f = 100e6 + (np.arange(8192) - 4096) * rate / 8192
open("/tmp/ozone-sweep/spectrum.csv", "w").write("frequency_hz,power_db\n" + "".join(f"{a:.3f},{b:.4f}\n" for a, b in zip(f, db)))
floor = np.sort(db.astype(np.float32))[4096]; above = db > floor + 30; e = np.flatnonzero(np.diff(np.concatenate(([0], above.view(np.int8), [0]))))
want = [f[a + np.argmax(db[a:b])] for a, b in zip(e[::2], e[1::2])]
a, err = ours({"type": "Analyze", "data": {"SpectrumFile": {"file_path": "/tmp/ozone-sweep/spectrum.csv", "format": "CSV", "freq_start_hz": float(f[0]), "freq_end_hz": float(f[-1]), "resolution_hz": rate / 8192, "threshold_db": 30.0}}, "detect_signals": True, "classify_modulations": False, "locate_emitters": False, "model_propagation": False})
report("spectrum CSV", a, err, want, rate, 8192)
