#!/usr/bin/env python3
"""EK80 reader against echopype: at each echo we report, echopype's pulse-compressed, calibrated Sv minus (our received power + the range
terms) must be one constant per channel (gain, pulse length), whatever the ping or range. usage (repo root): run with the refenv python."""
import json, os, subprocess, sys, warnings
warnings.filterwarnings("ignore")
ROOT = os.getcwd()
import numpy as np
import echopype as ep
sys.path.append(os.path.join(ROOT, "tools/calibration"))
from sweep_lib import R, run
for f in sorted(os.listdir(f"{R}/sonar")):
    if not f.endswith(".raw"): continue
    path = f"{R}/sonar/{f}"
    if os.path.getsize(path) > 15_000_000:      # echopype's calibration needs more memory than this machine has: both read the same head
        import struct, tempfile
        b = open(path, "rb").read(); i = n = 0
        while i + 16 <= len(b) and n < 100:
            n += b[i + 4:i + 8] == b"RAW3"; i += struct.unpack_from("<i", b, i)[0] + 8
        path = os.path.join(tempfile.mkdtemp(), f); open(path, "wb").write(b[:i])
    r = run("sonar", {"type": "Analyze", "data": {"SingleBeamFile": {"file_path": path, "format": "RAW", "frequency_hz": 200000.0}}, "extract_targets": False, "extract_bathymetry": False, "extract_biology": False, "extract_sub_bottom": False, "extract_signatures": False})
    if not r.get("success"): print(f[:30], r.get("error")); continue
    a = r["analysis"]
    # echopype keys filters on the whole 128-byte name field: a copy with the leftover bytes after the first NUL zeroed (reference only)
    import struct, tempfile
    b = bytearray(open(path, "rb").read()); i = 0
    while i + 16 <= len(b):
        n = struct.unpack_from("<i", b, i)[0]; kind = bytes(b[i + 4:i + 8])
        at = {b"FIL1": i + 20, b"RAW3": i + 16}.get(kind)
        if at is not None:
            z = b.index(0, at, at + 128) if 0 in b[at:at + 128] else at + 128
            b[z:at + 128] = bytes(at + 128 - z)
        i += n + 8
    copy = os.path.join(tempfile.mkdtemp(), f)
    open(copy, "wb").write(b)
    ed = ep.open_raw(copy, sonar_model="EK80")
    sv = ep.calibrate.compute_Sv(ed, waveform_mode="BB", encode_mode="complex")
    freqs = sorted({e["frequency_hz"] for e in a["echo_returns"]})
    c = a["mean_sound_speed_ms"]
    for k, ch in enumerate(sv["channel"].values):
        rng = sv["echo_range"].isel(channel=k).values; S = sv["Sv"].isel(channel=k).values
        times = sv["ping_time"].values.astype("datetime64[us]").astype(np.int64) / 1e6
        A = sv["sound_absorption"]; A = A.isel(channel=k) if "channel" in A.dims else A
        alpha = float(np.nanmedian(np.asarray(A)))   # a channel's slots at the other channel's ping times are empty
        nominal = float(np.asarray(sv["frequency_nominal"].sel(channel=ch)))
        echoes = [e for e in a["echo_returns"] if abs(e["frequency_hz"] - nominal) / nominal < 0.2]
        res = []; olds = []
        for e in echoes:
            i = int(round(e["two_way_travel_time_ms"] / 1000 / 8e-6))
            j = int(np.argmin(np.abs(times - e["timestamp"])))      # by time: the channels' pings are interleaved
            if i >= S.shape[1] or not np.isfinite(S[j, i]): continue
            x = rng[j, i]
            old = S[j, i] - (e["echo_strength_db"] + 20 * np.log10(x) + 2 * alpha * x)     # the constant that was missing (2026-12-13/14: 29.3 and 37.5 dB)
            if e.get("volume_backscatter_db") is not None: res.append(S[j, i] - e["volume_backscatter_db"])
            else: res.append(np.nan); olds.append(old)
        res = np.array(res)
        print(f"{f[:24]:24} {ch[-20:]:20} echoes {len(echoes)} compared {len(res)} | offset {np.median(res):.3f} dB, spread (p5..p95) {np.percentile(res,5):.3f}..{np.percentile(res,95):.3f} | range median {np.median([e['range_m'] for e in echoes]):.3f} m")
