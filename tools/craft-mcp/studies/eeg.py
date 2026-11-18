"""EEG / BCI study — what EEG primers teach a person to check, measured from a recording (NPZ: data [channels x samples] in microvolts, fs Hz, optional names; or CSV with a first line '# fs=250' and one column per channel; numpy).
Sources (web, 2026-11-18; PMC reviews, Fiveable BCI and signal-processing guides, Bitbrain artifacts post, Sapien Labs band-definition note): bands delta 0.5-4, theta 4-8, alpha 8-13, beta 13-30, gamma 30-100 Hz — but
a review of 135 studies found theta starting anywhere from 2.5 to 6.5 Hz and beta ending from 18 to 50 Hz, so the EDGES USED ARE STATED in the output; artifacts are physiological (eye, muscle, cardiac, respiration) or
technical; eye / low-frequency artifacts mimic delta-theta, muscle overlaps beta-gamma, electrode pops sit in the low frequencies; a single mastoid reference is a single point of failure (poor contact inflates variance), the
common average reference reduces that but an outlier channel still hurts; PSD by Fourier or Welch with absolute and relative band power. The searches returned little on 50/60 Hz line noise, Welch parameters or sampling-rate
choice, so the line-noise check (narrow peak vs neighbours) and Welch settings (2 s Hann, 50 % overlap) are generic choices of this project.
Measured per channel: Welch PSD, absolute and relative band power, dominant frequency (1-45 Hz), line-noise peak at 50 or 60 Hz (peak vs the median of +-5 Hz neighbours), flat / saturated channel flags, slow-drift
artifact share (windows with peak-to-peak above 5 x the median window), high-frequency (30-100 Hz) share; across channels: mean absolute correlation (a very high value hints at a shared-reference problem).
NOT computed: ICA / blink removal, epoching / ERPs, connectivity, source localisation, decoding accuracy, referencing re-computation.
(BCI uses the same signals; decoder performance is not measured.)"""
import numpy as np

BANDS = {"delta": (0.5, 4), "theta": (4, 8), "alpha": (8, 13), "beta": (13, 30), "gamma": (30, 100)}


def welch(x, fs, seg_s=2.0):
    n = int(seg_s * fs); n = min(n, len(x)); step = n // 2
    w = np.hanning(n); U = (w ** 2).sum()
    acc, k = 0, 0
    for s in range(0, len(x) - n + 1, step):
        seg = x[s:s + n]; seg = seg - seg.mean()
        acc = acc + np.abs(np.fft.rfft(seg * w)) ** 2 / (fs * U); k += 1
    f = np.fft.rfftfreq(n, 1 / fs)
    return f, (acc / max(k, 1)) * 2


def study_channel(x, fs):
    x = np.asarray(x, float)
    f, p = welch(x, fs)
    df = f[1] - f[0]
    tot = float(p[(f >= 0.5) & (f <= min(100, fs / 2))].sum() * df) or 1e-30
    bands = {}
    for k, (lo, hi) in BANDS.items():
        m = (f >= lo) & (f < min(hi, fs / 2))
        bp = float(p[m].sum() * df) if m.any() else 0.0
        bands[k] = {"abs_uv2": round(bp, 4), "relative": round(bp / tot, 4)}
    m = (f >= 1) & (f <= 45); dom = float(f[m][np.argmax(p[m])]) if m.any() else None
    line = None
    for lf in (50.0, 60.0):
        if lf < fs / 2 - 6:
            c = np.argmin(abs(f - lf)); nb = np.concatenate([p[(f > lf - 5) & (f < lf - 1)], p[(f > lf + 1) & (f < lf + 5)]])
            r = float(p[max(0, c - 1):c + 2].max() / (np.median(nb) + 1e-30))
            if line is None or r > line["peak_ratio"]: line = {"frequency_hz": lf, "peak_ratio": round(r, 1), "present": bool(r > 10)}
    w = int(fs); ptp = np.array([np.ptp(x[i:i + w]) for i in range(0, len(x) - w + 1, w)]) if len(x) >= w else np.array([np.ptp(x)])
    med = float(np.median(ptp)) or 1e-9
    # REAL-DATA ADDITION (KaraOne raw EEG, 2026-11-18): on real recordings `dominant_frequency_hz` is almost always the lowest bin (2-3 Hz) because of the 1/f background and slow drift, so it
    # says nothing about rhythms. Rhythms are PEAKS ABOVE the aperiodic background: fit a line in log-log over 2-40 Hz EXCLUDING 7-14 Hz (the alpha region), and report the strongest residual
    # peak in 4-40 Hz when it stands >= 3 dB above the fit; also band shares over 4-40 Hz only (so drift cannot dominate the relative powers).
    msk = (f >= 2) & (f <= 40)
    fit = msk & ~((f >= 7) & (f <= 14))
    peak = None; slope = None; rel440 = None
    if fit.sum() > 8:
        co = np.polyfit(np.log(f[fit]), np.log(p[fit] + 1e-30), 1); slope = round(float(co[0]), 3)
        rm = (f >= 4) & (f <= 40)
        resid = 10 * np.log10((p[rm] + 1e-30) / np.exp(np.polyval(co, np.log(f[rm]))))
        k = int(np.argmax(resid))
        if resid[k] >= 3.0:
            peak = {"frequency_hz": round(float(f[rm][k]), 2), "prominence_db": round(float(resid[k]), 1)}
        sel = (f >= 4) & (f <= min(40, fs / 2)); t440 = float(p[sel].sum()) or 1e-30
        rel440 = {n: round(float(p[(f >= lo) & (f < hi)].sum() / t440), 4) for n, (lo, hi) in (("theta", BANDS["theta"]), ("alpha", BANDS["alpha"]), ("beta", BANDS["beta"]))}
    # REAL-DATA ADDITION 2 (same KaraOne recording): (a) the recording was LOW-PASSED in hardware (PSD -10 dB at 50 Hz, -27 dB at 60 Hz, about -90 dB beyond 80 Hz), so "gamma 30-100 Hz" is mostly
    # filter roll-off: report the EFFECTIVE BANDWIDTH (first frequency above 20 Hz where the PSD is >= 20 dB below its 20-40 Hz median level); (b) a NARROWBAND SPIKE at exactly 30 Hz (+8-10 dB over its
    # neighbours on frontal / occipital channels) that the 50/60 Hz mains check could not see: list spectral spikes (local peaks >= 3x the median of the bins 1.5-4 Hz either side, within
    # 4 Hz .. the effective bandwidth) so any stimulus/clock/mains line is reported wherever it sits. Broad rhythms (alpha) are not spikes.
    ref = (f >= 20) & (f <= 40)
    bw = None
    if ref.any() and fs / 2 > 45:
        level = np.median(p[ref]); above = np.where((f > 20) & (p < level * 0.01))[0]
        bw = round(float(f[above[0]]), 1) if len(above) else round(float(fs / 2), 1)
    spikes = []
    hi_edge = min(bw if bw else fs / 2, fs / 2) - 1.0
    df_ = f[1] - f[0]; lo_k, hi_k = int(round(1.5 / df_)), int(round(4.0 / df_))
    for k in range(int(round(4.0 / df_)), int(hi_edge / df_)):
        if k - hi_k < 0 or k + hi_k >= len(p):
            continue
        neigh = np.concatenate([p[k - hi_k:k - lo_k + 1], p[k + lo_k:k + hi_k + 1]])
        # narrowness: a line's shoulders 1 Hz either side fall far below the peak (Hann-windowed sinusoid: ~-30 dB); a broad rhythm such as alpha only ~-3 dB (found by testing: a strong broad alpha bump passed the neighbour test alone)
        sh = int(round(1.0 / df_))
        narrow = p[k - sh] < 0.15 * p[k] and p[k + sh] < 0.15 * p[k]
        if narrow and p[k] == p[max(0, k - 2):k + 3].max() and p[k] > 3.0 * np.median(neigh):
            spikes.append({"frequency_hz": round(float(f[k]), 2), "ratio_to_neighbours": round(float(p[k] / np.median(neigh)), 1)})
    spikes = sorted(spikes, key=lambda d_: -d_["ratio_to_neighbours"])[:4]
    return {"bands": bands, "dominant_frequency_hz": dom, "aperiodic_slope_loglog_2_40": slope, "peak_above_aperiodic": peak, "relative_band_share_4_40": rel440, "effective_bandwidth_hz": bw, "spectral_spikes": spikes, "line_noise": line, "flat": bool(x.std() < 1e-6), "saturated_share": round(float(np.mean(np.abs(x) >= np.abs(x).max() * 0.999)) if x.std() > 1e-6 else 0.0, 4),
            "slow_artifact_window_share": round(float(np.mean(ptp > 5 * med)), 3), "high_frequency_share_30_100": bands["gamma"]["relative"]}


def study_data(data, fs, names=None):
    chs = [study_channel(x, fs) for x in data]
    corr = None
    if len(data) > 1:
        C = np.corrcoef(np.asarray(data, float)); iu = np.triu_indices(len(data), 1); v = np.abs(C[iu]); corr = round(float(np.nanmean(v)), 3)
    return {"fs": fs, "channels": len(chs), "seconds": round(len(data[0]) / fs, 2), "band_edges_hz_used": BANDS,
            "per_channel": [{"name": (names[i] if names else f"ch{i}"), **c} for i, c in enumerate(chs)], "mean_abs_channel_correlation": corr}


def study(path):
    if path.endswith(".npz"):
        z = np.load(path); data, fs = z["data"], float(z["fs"]); names = [str(x) for x in z["names"]] if "names" in z else None
    else:
        with open(path, encoding="utf8") as fh: first = fh.readline()
        fs = float(first.split("fs=")[1].split()[0]); data = np.loadtxt(path, delimiter=",", skiprows=1).T; names = None
    r = study_data(data, fs, names)
    r["not_computed"] = ["ICA / blink removal", "epoching / ERPs", "connectivity", "source localisation", "decoding accuracy", "referencing re-computation"]
    return r
