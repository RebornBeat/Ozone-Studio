"""Raw FMCW radar study (REAL data): TI IWR6843AOP + DCA1000 recordings of the open Zenodo set 10.5281/zenodo.23762780 (CC BY 4.0, Barvik & Hruby), configuration read from the
recording's own `_acquisition.json`. Read-only; numpy only. What radar-processing primers teach, measured from the raw ADC samples:
  range = c * f_beat / (2 * slope); range profile = windowed FFT over the fast-time samples; the chest is the range bin whose slow-time PHASE moves most in the respiration band;
  displacement = lambda * dphi / (4 pi) (lambda = c / f0, ~5 mm at 60.25 GHz); breathing rate = spectral peak of the unwrapped phase in 0.1-0.7 Hz; heart rate = peak in 0.8-2.5 Hz
  of the high-passed phase; the heart rate is compared with the finger-PPG pulse reference (Pulse.txt, bpm, 4 Hz) when it is given.
The sample layout is NOT assumed: complex int16 may be I,Q interleaved or TI's pairs (I0 I1 Q0 Q1); both are tried and the one with the sharper range spectrum wins (reported).
NOT computed: angle of arrival, Doppler/velocity maps (config B has only 4 chirps per frame), clutter/MTI filtering beyond mean removal, motion rejection, multi-person separation."""
import json, os, re
import numpy as np

C = 299792458.0


def load_config(acq_path):
    with open(acq_path) as fh:
        a = json.load(fh)
    ph, ex = a["physical"], a["expected"]
    return {"frames": ex["frames"], "chirps": ex["chirps_per_frame"], "rx": ex["rx"], "samples": ex["samples"], "fs": ph["fs_ksps"] * 1e3,
            "slope": ph["slope_mhz_us"] * 1e12, "f0": ph["start_ghz"] * 1e9, "frame_dt": ph["frame_period_ms"] / 1e3,
            "start_utc": a["timing"]["record_start_utc"], "stem": a["stem"]}


def read_iq(bin_path, cfg, max_frames=None, layout="iq"):
    F = cfg["frames"] if max_frames is None else min(max_frames, cfg["frames"])
    C_, R, S = cfg["chirps"], cfg["rx"], cfg["samples"]
    n = F * C_ * R * S * 2
    raw = np.fromfile(bin_path, dtype="<i2", count=n).astype(np.float32)
    F = len(raw) // (C_ * R * S * 2)
    raw = raw[: F * C_ * R * S * 2]
    if layout == "iq":          # I,Q,I,Q ...
        a = raw.reshape(F, C_, R, S, 2)
        return a[..., 0] + 1j * a[..., 1]
    if layout == "pairs":       # TI LVDS pairs: I0 I1 Q0 Q1 | I2 I3 Q2 Q3 ...
        a = raw.reshape(F, C_, R, S // 2, 2, 2)           # [..., I/Q, pair idx]
        z = a[..., 0, :] + 1j * a[..., 1, :]
        return z.reshape(F, C_, R, S)
    raise ValueError("unknown layout")


def range_axis(cfg, nfft):
    return np.arange(nfft // 2) * cfg["fs"] / nfft * C / (2 * cfg["slope"])


def range_fft(x, nfft=256):
    w = np.hanning(x.shape[-1])
    xz = (x - x.mean(axis=-1, keepdims=True)) * w
    return np.fft.fft(xz, n=nfft, axis=-1)[..., : nfft // 2]


def sharpness(x, cfg, nfft=256):
    P = (np.abs(range_fft(x, nfft)) ** 2).mean(axis=tuple(range(x.ndim - 1)))
    r = range_axis(cfg, nfft); m = (r > 0.3) & (r < 3.5)
    return float(P[m].max() / np.median(P[m]))


def pick_layout(bin_path, cfg):
    sc = {}
    for lay in ("iq", "pairs"):
        sc[lay] = sharpness(read_iq(bin_path, cfg, max_frames=300, layout=lay), cfg)
    return max(sc, key=sc.get), sc


def spectrum_peak(sig, fs, lo, hi):
    sig = sig - sig.mean()
    n = len(sig); nfft = 1 << int(np.ceil(np.log2(n * 8)))
    S = np.abs(np.fft.rfft(sig * np.hanning(n), nfft)); f = np.fft.rfftfreq(nfft, 1 / fs)
    m = (f >= lo) & (f <= hi)
    i = np.argmax(S[m]); return float(f[m][i]), float(S[m][i] / (np.median(S[m]) + 1e-12))


def study_files(bin_path, acq_path, pulse_path=None, win_s=30.0, hop_s=10.0, nfft=256):
    cfg = load_config(acq_path)
    layout, scores = pick_layout(bin_path, cfg)
    x = read_iq(bin_path, cfg, layout=layout)                 # F, chirps, rx, samples
    F = x.shape[0]
    RF = range_fft(x, nfft)                                    # F, chirps, rx, bins
    prof = (np.abs(RF) ** 2).mean(axis=(0, 1, 2))
    r = range_axis(cfg, nfft)
    # static reflectors: strongest local maxima of the mean profile in 0.3-3.5 m
    m = (r > 0.3) & (r < 3.5)
    idx = [i for i in np.where(m)[0][1:-1] if prof[i] > prof[i - 1] and prof[i] > prof[i + 1]]
    top = sorted(idx, key=lambda i: -prof[i])[:5]
    static = [{"range_m": round(float(r[i]), 3), "power_db": round(float(10 * np.log10(prof[i] + 1e-12)), 1)} for i in top]
    # slow time: average the chirps of a frame (coherent), keep rx separate
    z = RF.mean(axis=1)                                        # F, rx, bins
    fs_slow = 1.0 / cfg["frame_dt"]
    lam = C / cfg["f0"]
    # chest bin = the bin whose phase has the best respiration-band SIGNAL-TO-NOISE: the breathing peak (0.1-0.7 Hz) against the median of the 0.7-5 Hz phase noise floor.
    # (The first version used total respiration-band phase VARIANCE and picked a nearer, weaker bin for the 2 m recording: broadband phase noise of weak bins inflates variance —
    # found on real data, checked against DARTscope's independent target-range estimate, NOT against the protocol distance.)
    cand = np.where((r > 0.5) & (r < 3.4) & (prof > np.median(prof[m]) * 3))[0]
    best, best_v = None, -1
    for b in cand:
        v = 0.0
        for k in range(z.shape[1]):
            ph = np.unwrap(np.angle(z[:, k, b]))
            ph = ph - np.polyval(np.polyfit(np.arange(F), ph, 1), np.arange(F))
            S = np.abs(np.fft.rfft(ph * np.hanning(F))) ** 2; f = np.fft.rfftfreq(F, 1 / fs_slow)
            sig = S[(f > 0.1) & (f < 0.7)].max(); noise = np.median(S[(f > 0.7) & (f < 5.0)]) + 1e-12
            v += float(sig / noise)
        if v > best_v: best, best_v = b, v
    out = {"stem": cfg["stem"], "layout": layout, "layout_sharpness": {k: round(v, 1) for k, v in scores.items()}, "frames": F, "duration_s": round(F / fs_slow, 1),
           "range_resolution_m": round(C / (2 * cfg["slope"] * cfg["samples"] / cfg["fs"]), 4), "static_reflectors": static}
    if best is None:
        out["chest"] = None; return out
    # phase signal: combine rx by taking the phase of the rx-summed complex signal after aligning rx phases to rx0 (mean phase offset)
    ref = z[:, 0, best]
    comb = ref.copy()
    for k in range(1, z.shape[1]):
        off = np.angle((z[:, k, best] * np.conj(ref)).mean())
        comb = comb + z[:, k, best] * np.exp(-1j * off)
    ph = np.unwrap(np.angle(comb)); ph = ph - np.polyval(np.polyfit(np.arange(F), ph, 1), np.arange(F))
    disp_mm = ph * lam / (4 * np.pi) * 1e3
    out["chest"] = {"range_m": round(float(r[best]), 3), "respiration_displacement_mm_rms": round(float(np.std(disp_mm)), 3)}
    resp, heart = [], []
    w = int(win_s * fs_slow); h = int(hop_s * fs_slow)
    for s0 in range(0, F - w + 1, h):
        seg = ph[s0:s0 + w]
        fr, qr = spectrum_peak(seg, fs_slow, 0.1, 0.7)
        # heart: remove the respiration by a high-pass (subtract a 1 s moving average repeatedly is crude; use FFT-domain mask above 0.8 Hz)
        S = np.fft.rfft((seg - seg.mean()) * np.hanning(len(seg))); f = np.fft.rfftfreq(len(seg), 1 / fs_slow)
        S2 = S.copy(); S2[f < 0.8] = 0
        hs = np.fft.irfft(S2, n=len(seg))
        fh, qh = spectrum_peak(hs, fs_slow, 0.8, 2.5)
        resp.append({"t0_s": round(s0 / fs_slow, 1), "resp_bpm": round(fr * 60, 1), "resp_peak_ratio": round(qr, 1), "heart_bpm": round(fh * 60, 1), "heart_peak_ratio": round(qh, 1)})
    out["windows"] = resp
    out["respiration_bpm_median"] = round(float(np.median([x["resp_bpm"] for x in resp])), 1) if resp else None
    out["respiration_bpm_range"] = [min(x["resp_bpm"] for x in resp), max(x["resp_bpm"] for x in resp)] if resp else None
    if pulse_path:
        out["reference"] = compare_pulse(out, cfg, pulse_path, win_s)
    out["not_computed"] = ["angle of arrival", "Doppler/velocity map (4 chirps per frame)", "motion rejection / quality gating", "multi-person separation"]
    return out


def read_pulse(pulse_path):
    rows = []; date = None
    for line in open(pulse_path, errors="ignore"):
        m = re.match(r"Start Time:\s*(\d+)\.(\d+)\.(\d+)", line)
        if m: date = (int(m.group(3)), int(m.group(2)), int(m.group(1)))
        m = re.match(r"(\d+):(\d+):(\d+),(\d+);\s*(\d+)", line)
        if m: rows.append((int(m.group(1)) * 3600 + int(m.group(2)) * 60 + int(m.group(3)) + int(m.group(4)) / 1000.0, int(m.group(5))))
    return date, rows


def compare_pulse(out, cfg, pulse_path, win_s):
    import datetime as dt
    date, rows = read_pulse(pulse_path)
    start = dt.datetime.fromisoformat(cfg["start_utc"]) + dt.timedelta(hours=2)    # local time of the dataset (CEST, UTC+2)
    t0 = start.hour * 3600 + start.minute * 60 + start.second + start.microsecond / 1e6
    ts = np.array([r[0] for r in rows]); vs = np.array([r[1] for r in rows], float)
    diffs, kept = [], 0
    for w in out["windows"]:
        a, b = t0 + w["t0_s"], t0 + w["t0_s"] + win_s
        sel = (ts >= a) & (ts < b) & (vs > 30)
        if sel.sum() < 20: continue
        ref = float(np.median(vs[sel])); kept += 1
        w["ref_pulse_bpm"] = ref; diffs.append(w["heart_bpm"] - ref)
    if not diffs: return {"windows_compared": 0}
    d = np.array(diffs)
    return {"windows_compared": kept, "heart_abs_error_bpm_median": round(float(np.median(np.abs(d))), 2), "heart_within_3bpm_share": round(float((np.abs(d) <= 3).mean()), 3), "heart_within_5bpm_share": round(float((np.abs(d) <= 5).mean()), 3),
            "chance_within_3bpm_share_of_the_1.7bpm_wide_band": round(float(6.0 / (2.5 * 60 - 0.8 * 60)), 3)}


def study(path):
    """Tool entry (craft_study.py radar_raw <path-to-*_Raw_0.bin>): the acquisition record is found next to the bin (`<stem>_acquisition.json`); the PPG pulse reference is used when a
    `reference_zip/**/<session>_<YYYY-MM-DD>/Pulse.txt` for the recording's date exists beside it (README: SOMNOtouch, 4 Hz bpm). Also reports DARTscope's own quality.json target range
    when present, as an independent cross-check of the chest range (the protocol distance is NOT the chip-to-chest distance: 1.0 m protocol read ~1.0-1.2 m)."""
    d = os.path.dirname(os.path.abspath(path)); stem = os.path.basename(path).split("_Raw_")[0]
    acq = os.path.join(d, stem + "_acquisition.json")
    if not os.path.exists(acq): raise ValueError("no <stem>_acquisition.json next to the .bin (only DARTscope set-1 style recordings are supported)")
    cfg = load_config(acq); day = cfg["start_utc"][:10]
    pulse = None
    for root, _, files in os.walk(os.path.join(d, "reference_zip")):
        if "Pulse.txt" in files and day in root: pulse = os.path.join(root, "Pulse.txt")
    out = study_files(path, acq, pulse)
    q = os.path.join(d, stem + "_quality.json")
    if os.path.exists(q):
        with open(q) as fh:
            m = json.load(fh).get("metrics", {})
        out["dartscope_quick_check"] = {"target_range_m": m.get("target_range_m"), "range_p05_p95_m": [m.get("range_p05_m"), m.get("range_p95_m")], "static_reflectors": m.get("static_reflectors")}
    return out


if __name__ == "__main__":
    import sys
    print(json.dumps(study(sys.argv[1])))
