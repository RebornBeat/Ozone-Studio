"""Signal graph (EEG / IMU / haptic / generic multichannel) — CONVERGED onto the native EEG engine (2026-11-27; EDITED, not run).
Measurement is native: `SignalWindows` (signal_windows.rs — a faithful port of the previous numpy extractor, now sigseries_legacy.py) gives
channel stats (mean / std / flat / saturated share), per-window channel power, the peak channel per band per window, and channel-pair
Pearson r of per-window power (|r| >= 0.5, the legacy nomination rule). This file only READS the array (.npz / .npy / .csv — native readers
for these are a recorded OPEN item) and maps the result: Recording > Channel, Window chunks (Precedes chain), Band nodes, DetectedAt{band,
power} (window -> peak channel), CorrelatesWith{r}. The sampling rate is never assumed (OZONE_SIGNAL_FS or a .npz `fs`)."""
import json, os, subprocess
import numpy as np
from graph_extract import G
from sigseries_legacy import load   # the array READER only (shared until the native readers exist); no measurement is taken from it
BANDS = {"delta": (1, 4), "theta": (4, 8), "alpha": (8, 13), "beta": (13, 30), "gamma": (30, 45)}   # the legacy's band definitions, passed explicitly
BIN = os.environ.get("OZONE_EEG_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "eeg"))

def extract(path):
    # 2026-11-30 (L6): a signal-layout .npz (data / fs / names) is READ NATIVELY by the eeg engine (arrays.rs), passed by path — the array is not
    # loaded here. Other inputs (.npy / .csv, 3-D spectral frames) still use the legacy array reader (recorded open item).
    if path.lower().endswith(".npz"):
        eeg_data, kind = {"FilePath": os.path.abspath(path)}, "time"
    else:
        a, fs, names, kind = load(path)
        eeg_data = {"Raw": {"channels": [{"name": names[i], "data": [float(v) for v in a[i]], "unit": "as stored"} for i in range(a.shape[0])], "sample_rate": fs, "start_time": None}}
    raw = eeg_data
    bands = [{"name": b, "low_hz": lo, "high_hz": hi} for b, (lo, hi) in BANDS.items()] if kind == "time" else []
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "SignalWindows", "eeg_data": raw, "bands": bands, "window_s": 1.0, "min_abs_r": 0.5}}), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native EEG engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout); o = o.get("output", o)
    if not o.get("success"): raise RuntimeError(f"native EEG engine: {o.get('error')}")
    r = o["result"]; g = G()
    fs, n, nch = r["sample_rate"], r.get("samples") or 0, len(r["channels"])   # from the native result (exact), for both input paths
    rec = g.node("Recording", os.path.basename(path), f"{nch} channels, {n / fs:.1f} s at {fs:g} Hz ({kind})", channels=nch, seconds=round(n / fs, 2), fs=fs, kind=kind,
                 trailing_samples_not_windowed=r.get("trailing_samples_not_windowed"))
    ch = []
    for i, c in enumerate(r["channels"]):
        ch.append(g.node("Channel", c["name"], f"channel {c['name']}", index=i, mean=round(c["mean"], 5), std=round(c["std"], 5), flat=c["flat"], saturated_share=round(c["saturated_share"], 4)))
        g.edge(rec, ch[-1], "Contains")
    bn = {}
    for b in r.get("bands_analysed") or []:
        bn[b["name"]] = g.node("Band", b["name"], f"{b['name']} {b['low_hz']:g}-{b['high_hz']:g} Hz", low_hz=b["low_hz"], high_hz=b["high_hz"]); g.edge(rec, bn[b["name"]], "Contains")
    prev = None
    for w in r["windows"]:
        node = g.node("Window", f"{w['start_s']:g}-{w['end_s']:g} s", f"window {w['index']}", start_s=round(w["start_s"], 3), end_s=round(w["end_s"], 3), mean_power=round(w["mean_power"], 6))
        g.edge(rec, node, "Contains")
        if prev: g.edge(prev, node, "Precedes")
        prev = node
        for pk in w.get("band_peaks") or []: g.edge(node, ch[pk["channel"]], "DetectedAt", band=pk["band"], power=pk["power"], window=w["index"])
    # §A 60 (2026-12-01): CorrelatesWith{r} is the MEASUREMENT (kept); "functionally related" is a judgement — a judged YES adds a
    # FunctionallyRelated edge with its verdict record; an unjudged pair says the threshold only nominated it.
    for c in r.get("correlations") or []:
        j = c.get("judgement")
        g.edge(ch[c["a"]], ch[c["b"]], "CorrelatesWith", r=round(c["r"], 4), measure="Pearson r of per-window power", **({} if j else {"nominated_functional_relation": True}))
        if j and j.get("verdict") == "yes": g.edge(ch[c["a"]], ch[c["b"]], "FunctionallyRelated", judgement=j)
    return g.out([f"Signal {os.path.basename(path)}: {nch} channels, {len(r['windows'])} windows of {r['window_s']:g} s, {len(r.get('correlations') or [])} channel correlations (|r| >= 0.5; native engine)."],
                 bands="legacy EEG definitions (passed to the engine)" if bands else "none (spectral frames)", correlations_total=len(r.get("correlations") or []), rules=r.get("rules"), engine="native EEG SignalWindows", entry_points=[rec])
