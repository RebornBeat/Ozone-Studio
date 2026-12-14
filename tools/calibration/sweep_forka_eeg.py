#!/usr/bin/env python3
"""EEG readers (BrainVision, GDF 1.x / 2.x) against MNE. usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_forka_eeg.py"""
import os, struct, sys, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, mne
F = f"{R}/formats/eeg/"

def gdf125(out):
    """A GDF 1.25 file written from the specification, holding the first 20 s of a real PhysioNet recording (8 channels) and its events."""
    raw = mne.io.read_raw_edf(f"{R}/bci/eegmmidb_S001R04.edf", verbose="error").crop(0, 20, include_tmax=False)
    x = raw.get_data()[:8] * 1e6; fs = int(raw.info["sfreq"]); ns, spr = len(x), fs; records = x.shape[1] // fs
    dig = np.clip(np.round(x * 10), -32768, 32767).astype("<i2")
    h = bytearray(256); h[0:8] = b"GDF 1.25"; h[168:184] = b"2009081216150000"
    h[184:192] = struct.pack("<q", 256 * (ns + 1)); h[236:244] = struct.pack("<q", records); h[244:252] = struct.pack("<II", 1, 1); h[252:256] = struct.pack("<I", ns)
    block = lambda items, n: b"".join(i.ljust(n, b"\0")[:n] for i in items)
    v = block([c.strip(".").encode() for c in raw.ch_names[:8]], 16) + block([b""] * ns, 80) + block([b"uV"] * ns, 8)
    v += struct.pack(f"<{ns}d", *[-3276.8] * ns) + struct.pack(f"<{ns}d", *[3276.7] * ns) + struct.pack(f"<{ns}q", *[-32768] * ns) + struct.pack(f"<{ns}q", *[32767] * ns)
    v += block([b"HP:0.1Hz"] * ns, 80) + struct.pack(f"<{ns}i", *[spr] * ns) + struct.pack(f"<{ns}i", *[3] * ns) + bytes(32 * ns)
    data = b"".join(dig[c, r * fs:(r + 1) * fs].tobytes() for r in range(records) for c in range(ns))
    pos = [int(a * fs) + 1 for a in raw.annotations.onset]; typ = [768 + i % 3 for i in range(len(pos))]
    ev = bytes([1]) + fs.to_bytes(3, "little") + struct.pack("<I", len(pos)) + struct.pack(f"<{len(pos)}I", *pos) + struct.pack(f"<{len(typ)}H", *typ)
    open(out, "wb").write(bytes(h) + v + data + ev)

gdf125(F + "converted_1.25.gdf")

def ours(path):
    r = run("eeg", {"type": "Analyze", "eeg_data": {"FilePath": path}})
    if not r.get("success"): return None, r.get("error")
    a = r["result"]; return a.get("analysis") or a.get("recording") or a, None

for name, load in (("test_NO.vhdr", mne.io.read_raw_brainvision), ("test_1ch.gdf", mne.io.read_raw_gdf), ("test_gdf_1.99.gdf", mne.io.read_raw_gdf), ("converted_1.25.gdf", mne.io.read_raw_gdf)):
    a, err = ours(F + name)
    try: m = load(F + name, verbose="error")
    except Exception as e: print(name, "reference cannot read:", str(e)[:120], "| ours:", err or "read"); continue
    if a is None: print(name, "ours:", err); continue
    # whole-recording power per channel is compared through the band powers: recompute them from MNE's samples with the same Welch settings
    from scipy.signal import welch
    x = m.get_data(); fs = m.info["sfreq"]
    print(f"{name:20} channels {len(a['channels'])}/{len(m.ch_names)} | rate {a['sample_rate']}/{fs} | samples {a['num_samples']}/{x.shape[1]} | events {len(a['events'])}/{len(m.annotations)}", end="")
    seg = 1
    while seg * 2 <= int(round(fs)): seg *= 2
    worst = 0.0; count = 0; at = None
    edges = {"delta": (0.5, 4), "theta": (4, 8), "alpha": (8, 13), "beta": (13, 30), "gamma": (30, 100)}
    names = list(m.ch_names)
    for bp in a["band_powers"]:
        ch = bp["channel"]; k = str(bp["band"]["name"]).lower()
        if ch not in names or k not in edges: continue
        v = x[names.index(ch)]; unit = a["channels"][names.index(ch)]["unit"].lower()
        v = v * {"uv": 1e6, "µv": 1e6, "μv": 1e6, "nv": 1e9, "mv": 1e3, "v": 1.0}[unit]
        chunk = int(60 * fs); ps, ws = [], []
        for s in range(0, len(v), chunk):
            part = v[s:s + chunk]
            if len(part) < seg * 3 // 2: continue
            f, p = welch(part, fs, window=np.hanning(seg), noverlap=seg // 2, detrend="constant"); ps.append(p); ws.append((len(part) - seg) // (seg // 2) + 1)
        if not ps: continue
        p = np.average(ps, axis=0, weights=ws); lo, hi = edges[k]; want = p[(f >= lo) & (f < hi)].sum() * (f[1] - f[0])
        if want > 0:
            d = abs(bp["absolute_power"] - want) / want; count += 1
            if d > worst: worst, at = d, (ch, k, unit, bp["absolute_power"], want)
    print(f" | band powers {count}, worst relative difference {worst:.1e}", at if worst > 1e-3 else "")
