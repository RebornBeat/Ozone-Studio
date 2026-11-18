"""EEG spectral-feature study — for recordings that are ALREADY frequency features, i.e. an array (frames, channels, bins) of non-negative spectral magnitudes, which is what the REAL Sentdex
BCI dataset (tools/cerebrix-mcp/data/sentdex_extracted, 1 230 OpenBCI 16-channel sessions, shape (250, 16, 60)) is. The earlier `eeg` study (studies/eeg.py) was written and tested on synthetic
raw microvolt time series and cannot read this: REAL DATA showed the format difference (found 2026-11-18). Everything here is computed from the array; nothing is labelled by filename or model.

What the real data taught (and the study therefore reports instead of assuming):
  * the bin axis has no stated frequency step. Bins are ASSUMED 1 Hz each (bin k ~ k Hz) because the mean spectrum of a real file rises to a peak near bins 9-11 and falls (alpha); the
    study reports the observed peak bin and whether it lies in 8-13 as evidence for the assumption — it does not prove it. Band edges used are stated in the output.
  * frames are NOT independent samples: neighbouring frames correlate ~0.99 (overlapping windows), so per-frame statistics overstate the evidence; the study reports lag-1 autocorrelation and
    works at the FILE level for class comparisons.
  * a channel can be an outlier (one real channel's mean magnitude is several times the others) — flagged with a robust z (median / MAD).
  * class differences must be judged against chance: `contrast` compares labelled folders with effect sizes (Cohen's d per channel x band) AND a label-permutation null for the largest |d|.
Measured per file: mean spectrum, dominant bin, band shares (delta 1-4, theta 4-8, alpha 8-13, beta 13-30, gamma 30-60 bins), spectral slope (log-log fit over bins 3-40, the "1/f" exponent), per-channel
mean magnitude + outlier channels, artifact frames (frame total magnitude > 5 x median frame total), frame smoothness (lag-1 autocorrelation of the frame totals), channel correlation (mean |r| of
channel band-power series).
NOT computed: decoding accuracy, source localisation, ICA, connectivity beyond correlation, absolute microvolt scale (magnitudes are unitless features here)."""
import glob, os
import numpy as np

BANDS = {"delta": (1, 4), "theta": (4, 8), "alpha": (8, 13), "beta": (13, 30), "gamma": (30, 60)}


def _band_means(sp):
    """sp: (channels, bins) -> (channels, n_bands) mean magnitude per band (bins clipped to the array)."""
    nb = sp.shape[-1]
    return np.stack([sp[..., lo:min(hi, nb)].mean(-1) for lo, hi in BANDS.values()], -1)


def study_array(a):
    a = np.asarray(a, float)
    if a.ndim != 3:
        raise ValueError("expected (frames, channels, bins)")
    fr, ch, nb = a.shape
    sp = a.mean(0)                      # (channels, bins)
    mean_spec = sp.mean(0)              # (bins,)
    lo, hi = 1, min(nb, 45)
    dom = int(lo + np.argmax(mean_spec[lo:hi]))
    bm = _band_means(sp)
    tot = bm.sum(1, keepdims=True)
    shares = (bm / np.maximum(tot, 1e-12)).mean(0)
    # spectral slope over bins 3-40
    k = np.arange(3, min(nb, 40))
    slope = float(np.polyfit(np.log(k), np.log(np.maximum(mean_spec[k], 1e-12)), 1)[0]) if len(k) > 3 else None
    # channel outliers (robust z of channel mean magnitude)
    cm = a.mean((0, 2))
    med = np.median(cm); mad = np.median(np.abs(cm - med)) * 1.4826 or 1e-12
    z = (cm - med) / mad
    outliers = [{"channel": int(i), "mean_magnitude": round(float(cm[i]), 3), "robust_z": round(float(z[i]), 2)} for i in range(ch) if abs(z[i]) > 3.5]
    # artifact frames + smoothness on the frame total magnitude
    ft = a.sum((1, 2))
    art = float(np.mean(ft > 5 * np.median(ft)))
    x = ft - ft.mean()
    ac1 = float((x[:-1] @ x[1:]) / max(x @ x, 1e-12)) if fr > 2 else None
    # channel correlation of per-frame alpha-band power
    ab = a[:, :, 8:13].mean(2) if nb >= 13 else a.mean(2)
    c = np.corrcoef(ab.T) if ab.shape[0] > 3 else np.eye(ch)
    mc = float(np.nanmean(np.abs(c[np.triu_indices(ch, 1)])))
    return {
        "shape": [fr, ch, nb],
        "bin_axis_assumption": "bins treated as ~1 Hz each (not stated by the dataset)",
        "dominant_bin_1_to_45": dom,
        "assumption_evidence": {"peak_in_alpha_8_13": bool(8 <= dom <= 13), "observed_peak_bin": dom},
        "band_edges_bins": BANDS,
        "band_share_mean_over_channels": {n: round(float(v), 4) for n, v in zip(BANDS, shares)},
        "spectral_slope_loglog_3_40": None if slope is None else round(slope, 3),
        "channel_mean_magnitude": [round(float(v), 3) for v in cm],
        "outlier_channels": outliers,
        "artifact_frame_share": round(art, 4),
        "frame_total_lag1_autocorr": None if ac1 is None else round(ac1, 3),
        "frames_are_independent": bool(ac1 is not None and ac1 < 0.5),
        "mean_abs_channel_correlation_alpha": round(mc, 3),
        "not_computed": ["decoding accuracy", "source localisation", "ICA", "connectivity beyond correlation", "absolute microvolt scale"],
    }


def study(path):
    return study_array(np.load(path))


def _file_features(path):
    a = np.load(path)
    return _band_means(a.mean(0))       # (channels, n_bands)


def contrast(root, labels=("left", "right", "none"), n=120, shuffles=300, seed=0):
    """root/<label>/*.npy -> file-level features (channels x bands), Cohen's d per pair, and a LABEL-PERMUTATION null for the largest |d| (the chance level of 'the best of all channel x band
    comparisons'). Subsamples n files per label (never the whole 2.3 GB at once)."""
    rng = np.random.default_rng(seed)
    feats = {}
    for lab in labels:
        files = sorted(glob.glob(os.path.join(root, lab, "*.npy")))
        if not files:
            raise FileNotFoundError(f"no .npy files under {root}/{lab}")
        sel = rng.choice(len(files), min(n, len(files)), replace=False)
        feats[lab] = np.stack([_file_features(files[i]) for i in sel])
    def d(x, y):
        s = np.sqrt((x.var(0, ddof=1) + y.var(0, ddof=1)) / 2)
        return (x.mean(0) - y.mean(0)) / np.maximum(s, 1e-12)
    out = {"files_per_label": {k: int(v.shape[0]) for k, v in feats.items()}, "bands": list(BANDS), "pairs": {}}
    for i, a in enumerate(labels):
        for b in labels[i + 1:]:
            D = d(feats[a], feats[b])
            obs = float(np.abs(D).max())
            ci, bi = np.unravel_index(np.argmax(np.abs(D)), D.shape)
            both = np.concatenate([feats[a], feats[b]]); na = len(feats[a])
            null = []
            for _ in range(shuffles):
                p = rng.permutation(len(both))
                null.append(float(np.abs(d(both[p[:na]], both[p[na:]])).max()))
            null = np.array(null)
            out["pairs"][f"{a}_vs_{b}"] = {
                "max_abs_d": round(obs, 3), "at_channel": int(ci), "at_band": list(BANDS)[int(bi)],
                "mean_abs_d_all_channel_bands": round(float(np.abs(D).mean()), 3),
                "permutation_null_max_abs_d_median": round(float(np.median(null)), 3),
                "permutation_null_max_abs_d_p95": round(float(np.percentile(null, 95)), 3),
                "exceeds_chance_p95": bool(obs > np.percentile(null, 95)),
                "permutation_p": round(float((np.sum(null >= obs) + 1) / (shuffles + 1)), 4),
            }
    out["note"] = "effect sizes at the file level (frames are smoothed, not independent); the permutation null is the chance level of the best of all channel x band comparisons"
    return out


def session_contrast(root, labels=("left", "right", "none"), gap_s=600, shuffles=300, seed=0):
    """WITHIN-SESSION class contrast (added after the real data showed the confound): the Sentdex files are timestamp-named; a gap of more than `gap_s` seconds starts a new SESSION
    (32 of them in the real data), labels come in runs, and several sessions hold a single label — so pooling files confounds class with session (electrode impedance / day). Here, for each
    label pair only sessions containing BOTH labels are used, features are centred per session, Cohen's d is computed on the centred features, and the permutation null shuffles labels
    WITHIN each session. Uses every file (features cached next to the data as eeg_band_features.npz)."""
    rng = np.random.default_rng(seed)
    cache = os.path.join(root, "..", "eeg_band_features.npz")
    items = []
    if os.path.exists(cache):
        z = np.load(cache, allow_pickle=False)
        if list(z["labels_order"]) == list(labels):
            items = list(zip(z["ts"].tolist(), [labels[i] for i in z["lab"]], list(z["feat"])))
    if not items:
        for li, lab in enumerate(labels):
            for f in sorted(glob.glob(os.path.join(root, lab, "*.npy"))):
                items.append((int(os.path.basename(f)[:-4]), lab, _file_features(f)))
        items.sort(key=lambda t: t[0])
        try:
            np.savez(cache, ts=np.array([t[0] for t in items]), lab=np.array([labels.index(t[1]) for t in items]), feat=np.stack([t[2] for t in items]), labels_order=np.array(labels))
        except Exception:
            pass
    items.sort(key=lambda t: t[0])
    ts = np.array([t[0] for t in items]); lab = np.array([t[1] for t in items]); F = np.stack([t[2] for t in items])
    sess = np.concatenate([[0], np.cumsum(np.diff(ts) > gap_s)])
    def d(x, y):
        sd = np.sqrt((x.var(0, ddof=1) + y.var(0, ddof=1)) / 2)
        return (x.mean(0) - y.mean(0)) / np.maximum(sd, 1e-12)
    out = {"files": int(len(items)), "sessions": int(sess.max() + 1), "single_label_sessions": int(sum(1 for k in range(sess.max() + 1) if len(set(lab[sess == k])) == 1)), "pairs": {}}
    out["label_transitions_in_time_order"] = int(np.sum(lab[1:] != lab[:-1]))
    for i, a in enumerate(labels):
        for b in labels[i + 1:]:
            use = [k for k in range(sess.max() + 1) if (np.any((sess == k) & (lab == a)) and np.any((sess == k) & (lab == b)))]
            m = np.isin(sess, use) & np.isin(lab, [a, b])
            Fm, lm, sm = F[m].copy(), lab[m], sess[m]
            for k in use:                                  # centre per session
                Fm[sm == k] -= Fm[sm == k].mean(0)
            def stat(labs):
                return float(np.abs(d(Fm[labs == a], Fm[labs == b])).max())
            D = d(Fm[lm == a], Fm[lm == b]); obs = float(np.abs(D).max()); ci, bi = np.unravel_index(np.argmax(np.abs(D)), D.shape)
            null = []
            for _ in range(shuffles):
                pl = lm.copy()
                for k in use:
                    idx = np.where(sm == k)[0]; pl[idx] = lm[rng.permutation(idx)]
                null.append(stat(pl))
            null = np.array(null)
            out["pairs"][f"{a}_vs_{b}"] = {"sessions_used": len(use), "files_used": int(m.sum()), "max_abs_d": round(obs, 3), "at_channel": int(ci), "at_band": list(BANDS)[int(bi)],
                "mean_abs_d_all_channel_bands": round(float(np.abs(D).mean()), 3), "permutation_null_p95": round(float(np.percentile(null, 95)), 3),
                "exceeds_chance_p95": bool(obs > np.percentile(null, 95)), "permutation_p": round(float((np.sum(null >= obs) + 1) / (shuffles + 1)), 4)}
    out["note"] = "within-session: only sessions containing both labels, features centred per session, labels permuted within session"
    return out
