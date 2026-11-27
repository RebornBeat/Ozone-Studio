# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). The pre-convergence numpy
# extractor; sigseries.py now maps the native EEG engine's SignalWindows (signal_windows.rs, a faithful port of this file's measurement).
# Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Signal graph (EEG / IMU / haptic / generic multichannel): Recording > Channel, 1-second Window chunks (Precedes chain), Band nodes, and which channel carries each band's peak power in each window.
Inputs: .npz {data (channels x samples), fs, names?}, .npy 2-D (channels x samples; fs from OZONE_SIGNAL_FS — REQUIRED, no default since 2026-11-26) or 3-D (frames x channels x bins — the Sentdex/OpenBCI spectral
frames, treated as channel power over time at OZONE_SIGNAL_FPS, default 25 as the Cerebrix docs state), .csv (samples x channels; fs from OZONE_SIGNAL_FS).
Bands are the standard EEG definitions (delta 1-4, theta 4-8, alpha 8-13, beta 13-30, gamma 30-45 Hz); band analysis needs real time-domain samples so 3-D spectral frames get channel power instead.
Edges: Contains, Precedes (window chain), DetectedAt{band, power} (window -> the channel with the largest power in that band), CorrelatesWith{r} between channels whose window-power series
correlate at |r| >= 0.5 (strongest 400 kept; a count of the rest is in `analysis`). Flat / saturated channels are flagged in properties."""
import os
import numpy as np
from graph_extract import G
BANDS = {"delta": (1, 4), "theta": (4, 8), "alpha": (8, 13), "beta": (13, 30), "gamma": (30, 45)}

def load(path):
    # 2026-11-26: no invented sampling rate — the old default 250 Hz is removed; a .npy / .csv needs OZONE_SIGNAL_FS (or use a .npz carrying fs)
    names, fs, kind = None, (float(os.environ["OZONE_SIGNAL_FS"]) if os.environ.get("OZONE_SIGNAL_FS") else None), "time"
    if path.endswith(".npz"):
        d = np.load(path, allow_pickle=True); a = np.asarray(d["data"], float)
        if "fs" in d.files: fs = float(d["fs"])
        if "names" in d.files: names = [str(x) for x in d["names"]]
    elif path.endswith(".npy"):
        a = np.load(path).astype(float)
        if a.ndim == 3: kind = "spectral-frames"; fs = float(os.environ.get("OZONE_SIGNAL_FPS", 25)); a = a.mean(axis=2).T      # (channels, frames)
    else:
        a = np.genfromtxt(path, delimiter=",", skip_header=0, invalid_raise=False)
        if np.isnan(a[0]).any(): a = a[1:]
        a = a.T
    if a.ndim != 2: raise ValueError("expected a 2-D (channels x samples) or 3-D (frames x channels x bins) array")
    if fs is None: raise ValueError(f"{os.path.basename(path)}: the sampling rate is not stated by the file — set OZONE_SIGNAL_FS (or provide a .npz with `fs`); none is assumed")
    return a, fs, names or [f"ch{i + 1}" for i in range(a.shape[0])], kind

def extract(path):
    a, fs, names, kind = load(path)
    nch, n = a.shape; g = G()
    rec = g.node("Recording", os.path.basename(path), f"{nch} channels, {n / fs:.1f} s at {fs:g} Hz ({kind})", channels=nch, seconds=round(n / fs, 2), fs=fs, kind=kind)
    ch = []
    for i in range(nch):
        x = a[i]
        ch.append(g.node("Channel", names[i], f"channel {names[i]}", index=i, mean=round(float(x.mean()), 5), std=round(float(x.std()), 5), flat=bool(x.std() < 1e-9), saturated_share=round(float(np.mean(np.abs(x) >= np.abs(x).max() * 0.999)), 4) if x.std() > 1e-9 else 1.0))
        g.edge(rec, ch[-1], "Contains")
    bands = {}
    if kind == "time":
        for b, (lo, hi) in BANDS.items():
            if hi < fs / 2: bands[b] = g.node("Band", b, f"{b} {lo}-{hi} Hz", low_hz=lo, high_hz=hi); g.edge(rec, bands[b], "Contains")
    wlen = max(1, int(fs)); nw = max(1, n // wlen); wn, prev = [], None; power = np.zeros((nch, nw))
    for w in range(nw):
        seg = a[:, w * wlen:(w + 1) * wlen]; power[:, w] = (seg ** 2).mean(axis=1)
        node = g.node("Window", f"{w}-{w + 1} s", f"1 s window {w}", start_s=round(w * wlen / fs, 3), end_s=round((w + 1) * wlen / fs, 3), mean_power=round(float(power[:, w].mean()), 6))
        g.edge(rec, node, "Contains")
        if prev: g.edge(prev, node, "Precedes")
        prev = node; wn.append(node)
        if kind == "time" and seg.shape[1] >= 8:
            sp = np.abs(np.fft.rfft(seg * np.hanning(seg.shape[1]), axis=1)) ** 2; fr = np.fft.rfftfreq(seg.shape[1], 1 / fs)
            for b, (lo, hi) in BANDS.items():
                if b in bands:
                    m = (fr >= lo) & (fr < hi)
                    if m.any():
                        bp = sp[:, m].sum(axis=1); k = int(np.argmax(bp))
                        if bp[k] > 0: g.edge(node, ch[k], "DetectedAt", band=b, power=float(bp[k]), window=w)
    corr = []
    if nw >= 3:
        for i in range(nch):
            for j in range(i + 1, nch):
                if power[i].std() > 0 and power[j].std() > 0:
                    r = float(np.corrcoef(power[i], power[j])[0, 1])
                    if abs(r) >= 0.5: corr.append((abs(r), i, j, r))
    corr.sort(reverse=True)
    for _, i, j, r in corr:   # 2026-11-26: every pair with |r| >= 0.5 (the 400 cap removed)
        g.edge(ch[i], ch[j], "CorrelatesWith", r=round(r, 4), measure="Pearson r of per-window power")
    return g.out([f"Signal {os.path.basename(path)}: {nch} channels, {nw} one-second windows, {len(corr)} channel correlations (|r| >= 0.5)."], bands="standard EEG definitions" if bands else "none (spectral frames)", correlations_total=len(corr), correlations_kept=len(corr), entry_points=[rec])
