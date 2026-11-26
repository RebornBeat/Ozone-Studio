#!/usr/bin/env python3
"""LEGACY measurement path + CLI (2026-11-26): `window_row` / `sound_window_row` measure with speech_study (PARITY REFERENCE, formants NOT validated);
the native helpers moved to baseline_native.py (remeasure_baselines.py uses those). Corpus baseline (written 2026-11-23): measure MANY real recordings with the validated speech ruler (speech_study.py), correct the F0 tracker's octave errors with a continuity
filter (reported, never silent), aggregate PER SPEAKER first and then per language / corpus / overall (counts and measured values only — no confidence scores), and draw SVG graphs.
  corpus_baseline.py measure <manifest.jsonl> <out.jsonl>   manifest rows: {"path","corpus","language","speaker","license","source"}; one output row per analysed window
  corpus_baseline.py aggregate <out.jsonl> <baseline.json> [<charts_dir>]
Continuity filter (the ruler's known limit, docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §9): in semitones, a frame more than 5 st from the running median of its voiced neighbours is
first tried at an octave up/down (kept if that lands within 1.5 st), else dropped; the share of corrected and dropped frames is stored per window. The RAW range is stored beside the corrected one.
Not computed: formant labels per vowel, jitter/shimmer, per-speaker identity (speaker ids are the corpus's own anonymous ids or an uploader hash)."""
import hashlib, json, math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import speech_study as S   # LEGACY measurement (parity reference): window_row / sound_window_row only
from baseline_native import engine_rows, DESC, NONSPEECH_DESC, q, dist, aggregate, svg_strip, draw   # native helpers (split 2026-11-26)

def continuity(f0, win=15, dev_st=5.0, fix_st=1.5):
    f0 = np.asarray(f0, float); idx = np.where(f0 > 0)[0]
    if len(idx) < 8: return f0.copy(), 0.0, 0.0
    st = 12 * np.log2(f0[idx] / 100.0); out = f0.copy(); fixed = dropped = 0
    for j, i in enumerate(idx):
        lo, hi = max(0, j - win // 2), min(len(idx), j + win // 2 + 1)
        med = float(np.median(st[lo:hi]))
        if abs(st[j] - med) > dev_st:
            for shift in (12.0, -12.0):
                if abs(st[j] + shift - med) <= fix_st:
                    out[i] = f0[i] * (2 ** (shift / 12.0)); fixed += 1; break
            else: out[i] = 0.0; dropped += 1
    n = len(idx); return out, fixed / n, dropped / n

def window_row(x, sr, meta):
    st = S.study_samples(x, sr); f0 = S.f0_track(x, sr); g, fix, drop = continuity(f0); v = g[g > 0]
    row = dict(meta); row["seconds"] = st["seconds"]; row["level_dbfs"] = st["level_dbfs"]
    row["voiced_fraction"] = st["f0"].get("voiced_fraction")
    row["f0_raw_range_st"] = st["f0"].get("range_semitones_p10_p90"); row["f0_raw_median_hz"] = st["f0"].get("median_hz")
    row["octave_fixed_share"] = round(fix, 4); row["octave_dropped_share"] = round(drop, 4)
    if len(v) >= 8:
        row["f0_median_hz"] = round(float(np.median(v)), 1)
        row["f0_range_st"] = round(float(12 * np.log2(np.percentile(v, 90) / np.percentile(v, 10))), 2)
    row["tilt_db_oct"] = st.get("spectral_tilt_db_per_octave_median"); row["syll_per_s"] = st.get("syllable_rate_per_s_estimate")
    row["pause_share"] = st.get("pauses", {}).get("share_of_time")
    fm = st.get("formants_hz", {})
    for k in ("F1", "F2", "F3"):
        if k in fm: row[k.lower() + "_hz"] = fm[k]["median"]
    return row

def measure(manifest, out, win_s=12.0, max_windows=3, nonspeech=False, engine=None):
    if engine:
        with open(out, "a") as fo:
            for line in open(manifest):
                for row in engine_rows(engine, json.loads(line), win_s, max_windows, nonspeech): fo.write(json.dumps(row) + "\n"); fo.flush()
        return
    sr = S.SR
    with open(out, "a") as fo:
        for line in open(manifest):
            m = json.loads(line)
            try: x = S.load(m["path"])
            except Exception as e:
                fo.write(json.dumps(dict(m, error=str(e)[:120])) + "\n"); continue
            n = int(win_s * sr); starts = list(range(0, max(1, len(x) - n + 1), n))[:max_windows] or [0]
            for k, a in enumerate(starts):
                seg = x[a:a + n]
                if len(seg) < 3 * sr: continue
                if float(np.sqrt(np.mean(seg ** 2))) < 1e-3: continue
                fo.write(json.dumps((sound_window_row if nonspeech else window_row)(seg, sr, dict(m, window=k))) + "\n"); fo.flush()

# ── NON-SPEECH sounds (mammals, birds, instruments, music, environment; written 2026-11-23, NOT yet run) ─────────────────────────────────────────────────────────────────────────
def sound_window_row(x, sr, meta):
    """General descriptors for any sound (no speech assumptions). F0 is reported only when the frame is clearly periodic (normalised autocorrelation peak > 0.5 over 60..4000 Hz)."""
    row = dict(meta); n = len(x); row["duration_s"] = round(n / sr, 2)
    row["level_dbfs"] = round(20 * math.log10(max(float(np.sqrt(np.mean(x ** 2))), 1e-9)), 2)
    X = np.abs(np.fft.rfft(x * np.hanning(n))) ** 2 + 1e-12; fq = np.fft.rfftfreq(n, 1 / sr)
    row["spectral_centroid_hz"] = round(float((fq * X).sum() / X.sum()), 1)
    row["spectral_flatness"] = round(float(np.exp(np.mean(np.log(X))) / np.mean(X)), 4)
    m = (fq >= 100) & (fq <= min(8000, sr / 2 - 1))
    row["spectral_tilt_db_oct"] = round(float(np.polyfit(np.log2(fq[m]), 10 * np.log10(X[m]), 1)[0]), 2)
    size, hop = int(0.040 * sr), int(0.010 * sr); fr = S.frames(x, size, hop); env = np.sqrt((fr ** 2).mean(axis=1)) if len(fr) else np.zeros(0)
    if len(env) > 4:
        d = np.diff(env); thr = np.percentile(np.abs(d), 90); row["onset_rate_per_s"] = round(float(((d > thr) & (d > 0)).sum() / (n / sr)), 2)
    lo, hi = max(2, int(sr / 4000)), int(sr / 60); f0s, hs = [], []
    for f in fr[:: max(1, len(fr) // 120 or 1)]:
        f = f - f.mean()
        if float(np.dot(f, f)) < 1e-8 * size: continue
        ac = np.correlate(f, f, "full")[size - 1:]; ac = ac / (ac[0] + 1e-12)
        neg = np.where(ac[lo:hi + 1] < 0)[0]   # the autocorrelation of any low-frequency signal is high at tiny lags: start after its first zero crossing (found: speech read as 4000 Hz)
        if len(neg) == 0: continue
        start = lo + int(neg[0]); seg = ac[start:hi + 1]
        if len(seg) < 3: continue
        k = int(np.argmax(seg)); hs.append(float(seg[k]))
        if seg[k] > 0.5: f0s.append(sr / (start + k))
    if hs: row["harmonic_ratio"] = round(float(np.median(hs)), 3)
    if len(f0s) >= 8:
        row["f0_median_hz"] = round(float(np.median(f0s)), 1); row["f0_range_st"] = round(float(12 * np.log2(np.percentile(f0s, 90) / np.percentile(f0s, 10))), 2)
    return row

if __name__ == "__main__":
    a = sys.argv
    if len(a) >= 4 and a[1] == "measure": measure(a[2], a[3], nonspeech="--nonspeech" in a, engine=(a[a.index("--engine") + 1] if "--engine" in a else None))
    elif len(a) >= 4 and a[1] == "aggregate": print(json.dumps(aggregate(a[2], a[3], a[4] if len(a) > 4 else None)["overall"]))
    else: print(__doc__)
