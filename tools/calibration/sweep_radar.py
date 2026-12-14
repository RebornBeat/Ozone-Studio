#!/usr/bin/env python3
"""Modality sweep 10: raw 60 GHz FMCW captures (IWR6843AOP + DCA1000) against the finger recorder worn at the same time: its pulse-rate
file, and breathing read three independent ways from its waveform (baseline, pulse amplitude, beat intervals).
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_radar.py  (recordings: every *.zip / extracted folder under ~/ozone-data/real/radar)"""
import csv, datetime, glob, json, os, re, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np
from scipy.signal import find_peaks, butter, filtfilt

D = f"{R}/radar/"
CFG = {r["config"]: r for r in csv.DictReader(open(D + "configurations.csv"))}
REC = {r["file_stem"]: r for r in csv.DictReader(open(D + "recordings.csv"))}
SESS = list(csv.DictReader(open(D + "reference_sessions.csv")))

def text(setn, sess, name):
    z = zipfile.ZipFile(D + f"reference_{setn}.zip")
    body = z.read(f"{setn}/reference/{sess}/{name}.txt").decode("latin1").split("Data:")[1].split()
    T, V = [], []
    for i in range(0, len(body) - 1, 2):
        h, m, s = body[i].rstrip(";").split(":"); T.append(int(h) * 3600 + int(m) * 60 + float(s.replace(",", "."))); V.append(float(body[i + 1]))
    return np.array(T), np.array(V)

def peak_rate(t, v, lo=0.1, hi=0.6):
    g = np.arange(t[0], t[-1], 0.25); x = np.interp(g, t, v); x = x - np.polyval(np.polyfit(g, x, 1), g); x *= np.hanning(len(x))
    f = np.arange(lo, hi, 0.002); P = np.abs(np.exp(-2j * np.pi * np.outer(f, g - g[0])) @ x) ** 2
    return 60 * f[P.argmax()]

def breathing_reference(T, V, a, b, win=30, step=5):
    m = (T >= a) & (T < b); t = T[m] - a; v = V[m]
    bb, aa = butter(3, [0.5 / 64, 8 / 64], "bandpass"); y = filtfilt(bb, aa, v); dist = int(0.4 * 128); p = np.std(y) * 0.5
    pk, _ = find_peaks(y, distance=dist, prominence=p); tr, _ = find_peaks(-y, distance=dist, prominence=p)
    series = {"baseline": (t[tr], v[tr]), "amplitude": (t[pk], y[pk] - np.interp(t[pk], t[tr], y[tr])), "interval": (t[pk][1:], np.diff(t[pk]))}
    out = {}
    for c in np.arange(win / 2, (b - a) - win / 2 + 1e-9, step):
        e = [peak_rate(tt[s], vv[s]) for tt, vv in series.values() if (s := (tt >= c - win / 2) & (tt < c + win / 2)).sum() > 8]
        if len(e) == 3 and np.std(e) <= 2: out[round(c)] = float(np.median(e))      # only where the three ways agree
    return out

for z in sorted(glob.glob(D + "S[12]-R*.zip")):
    with zipfile.ZipFile(z) as f:
        for n in f.namelist():
            if not n.endswith("/") and not os.path.exists(D + "raw/" + n.split("/", 1)[0] + "/" + os.path.basename(n)):
                os.makedirs(D + "raw/" + n.split("/", 1)[0], exist_ok=True)
                open(D + "raw/" + n.split("/", 1)[0] + "/" + os.path.basename(n), "wb").write(f.read(n))

for meta_path in sorted(glob.glob(D + "raw/*/*_acquisition.json")):
    stem = os.path.basename(meta_path)[:-len("_acquisition.json")]
    bins = sorted(glob.glob(meta_path.replace("_acquisition.json", "_Raw_*.bin")))
    row = REC.get(stem)
    if not bins or row is None: continue
    meta = json.load(open(meta_path)); c = CFG[row["config"]]
    lua = open(meta_path.replace("_acquisition.json", "_radar.lua")).read()
    prof = [float(x) for x in re.search(r"ProfileConfig\(([^)]*)\)", lua).group(1).split(",")]
    frame = [float(x) for x in re.search(r"FrameConfig\(([^)]*)\)", lua).group(1).split(",")]
    slope, ns, fs = prof[11], int(prof[13]), prof[14] * 1e3          # MHz/us, samples per chirp, ksps: from the capture's own script
    loops = int(frame[3]); chirps = (int(frame[1]) - int(frame[0]) + 1) * loops; period = frame[4] / 1000
    rx = 4
    if len(bins) > 1: print(f"{stem}: {len(bins)} raw parts; the reader takes one file — not run"); continue
    if int(frame[1]) != int(frame[0]) and "TDM" in c["transmitters"]:
        note = f"(TDM: {chirps} chirps averaged over the transmitters)"
    else: note = ""
    r = run("radar", {"type": "Analyze", "data": {"RawIQFile": {"file_path": bins[0], "sample_rate_hz": fs, "carrier_freq_hz": 62.3e9, "channels": rx,
        "frame": {"samples_per_chirp": ns, "chirps_per_frame": chirps, "frame_period_s": period, "chirp_slope_hz_per_s": slope * 1e12}}},
        "extract_targets": False, "extract_weather": False, "extract_velocity": False, "extract_sar": False, "extract_polarimetry": False})
    if not r.get("success"): print(stem, "|", r.get("error")); continue
    v = r["analysis"]["vital_signs"]
    setn = stem.split("-")[0].replace("S", "set"); sess = row["reference_session"]
    utc = datetime.datetime.fromisoformat(meta["timing"]["radar_start_utc"].replace("Z", "+00:00"))
    s = utc + datetime.timedelta(hours=2); t0 = s.hour * 3600 + s.minute * 60 + s.second + s.microsecond / 1e6        # reference clock: local, UTC+2
    print(f"{stem} [{row['activity']}; {row['protocol_position'] or 'position not logged'}; config {row['config']}] {note}")
    ref_p = ref_b = None
    if os.path.exists(D + f"reference_{setn}.zip") and sess:
        T, V = text(setn, sess, "Pulse"); ref_p = lambda a, b: (float(np.median(x)) if len(x := V[(T >= a) & (T < b) & (V > 0)]) else None)
        PT, PV = text(setn, sess, "Pleth"); ref_b = breathing_reference(PT, PV, t0, t0 + v["duration_s"])
    for k, sub in enumerate(v["subjects"]):
        line = f"  subject {k + 1}: nearest echo {sub['range_m']:.2f} m (strongest {sub['strongest_echo_range_m']:.2f}) | windows with body movement {len(sub['windows_with_body_movement'])}/{sub['windows']} | breathing {sub['breathing_per_min'] and round(sub['breathing_per_min'], 1)} | pulse {sub['pulse_per_min'] and round(sub['pulse_per_min'], 1)}"
        moved = set(round(x) for x in sub["windows_with_body_movement"])
        if ref_p:
            e = [abs(rate - m) for cen, rate in sub["pulse_windows"] if round(cen) not in moved and (m := ref_p(t0 + cen - 15, t0 + cen + 15))]
            b = [abs(rate - ref_b[round(cen)]) for cen, rate in sub["breathing_windows"] if round(cen) not in moved and round(cen) in ref_b]
            line += f" || pulse error median {np.median(e):.1f} (within 5: {sum(x <= 5 for x in e)}/{len(e)})" if e else " || no still window to compare pulse"
            line += f" | breathing error median {np.median(b):.1f} over {len(b)} agreed windows" if b else " | no agreed breathing window"
        print(line)
