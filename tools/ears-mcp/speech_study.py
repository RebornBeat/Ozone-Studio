#!/usr/bin/env python3
"""PARITY REFERENCE ONLY (2026-11-26): speech MEASUREMENT is the native audio engine (`Measure` / `Describe`, shared/acoustics.rs). This
Python study is kept to check the native engine against (test_engine_parity.py). Its 16 kHz order-12 formant estimator is NOT validated
(the Y17 grid showed F1 errors up to 184 %): do not fit, baseline or cite from its formants. Its own callers that remain: corpus_baseline.py
(helpers), test_engine_parity.py.

Speech study — measures a speech recording the way voice-science references describe the voice (read-only; numpy only). This is the EVALUATION tool of Voice Box stage S5
(docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md): it measures our engine, the Piper reference and real recordings with the SAME ruler.
Concepts (sources: docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §1–§2 — Oxford phonetics source–filter page, UNSW Wolfe, CCRMA formant synthesis): F0 = glottal pulse rate (typical 125 Hz male / 220 Hz female /
300 Hz child); FORMANTS = vocal-tract resonances (a uniform ~17.5 cm tube resonates near 500/1500/2500 Hz; a longer tract lowers them all); phonation type shows in the source: breathy = noisier, creaky = irregular
low pulses; the spectral slope of the voiced spectrum reflects the glottal source tilt.
Measured: level (dBFS) | F0 by normalised autocorrelation per 40 ms frame (60-500 Hz): median / p10 / p90 / range in semitones / voiced fraction / frame-to-frame relative change (a COARSE pitch-variability
measure — NOT cycle-level jitter) | formants F1-F3 by LPC (order 12, 25 ms Hamming frames on voiced frames, pre-emphasis 0.97): medians and interquartile spread | spectral tilt of voiced frames (dB/octave,
100-4000 Hz) | pauses (frames > 35 dB under the file's loud level, >= 150 ms): count and share | syllable-rate estimate (peaks of the smoothed energy envelope per second).
KNOWN LIMITS (measured on real speech, docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §9): the F0 tracker has no continuity constraint (octave jumps are REPORTED as `octave_jump_share_of_voiced_steps`, not corrected); formants are frame-wise LPC medians without phoneme labels or continuity (F3 can be a different resonance in some frames).
NOT computed: true cycle-level jitter/shimmer, glottal open quotient, harmonics-to-noise ratio, formant bandwidths, per-vowel formant tracks (no phoneme labelling), nasality."""
import json, os, subprocess, sys, tempfile, wave
import numpy as np

SR = 16000


def load(path):
    try:
        with wave.open(path, "rb") as w:
            ch, sw, sr, n = w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getnframes()
            raw = w.readframes(n)
        if sw == 2:
            x = np.frombuffer(raw, dtype="<i2").astype(np.float64) / 32768.0
            if ch > 1: x = x.reshape(-1, ch).mean(axis=1)
            return resample(x, sr, SR)
    except Exception:
        pass
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "x.raw")
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", path, "-f", "f32le", "-acodec", "pcm_f32le", "-ar", str(SR), "-ac", "1", "-y", out], check=True, timeout=120)
        return np.fromfile(out, dtype="<f4").astype(np.float64)


def resample(x, sr_in, sr_out):
    if sr_in == sr_out or len(x) == 0: return x
    n_out = int(round(len(x) * sr_out / sr_in))
    X = np.fft.rfft(x); m = n_out // 2 + 1
    Y = np.zeros(m, dtype=complex); k = min(m, len(X)); Y[:k] = X[:k]
    return np.fft.irfft(Y, n=n_out) * (n_out / len(x))


def frames(x, size, hop):
    n = 1 + max(0, (len(x) - size) // hop)
    return np.stack([x[i * hop:i * hop + size] for i in range(n)]) if n > 0 and len(x) >= size else np.zeros((0, size))


def f0_track(x, sr=SR, fmin=60.0, fmax=500.0, thr=0.35):
    size, hop = int(0.040 * sr), int(0.010 * sr)
    lo, hi = int(sr / fmax), int(sr / fmin)
    F = frames(x, size, hop); out = []
    for fr in F:
        fr = fr - fr.mean()
        e = float(np.dot(fr, fr))
        if e < 1e-6 * size: out.append(0.0); continue
        ac = np.correlate(fr, fr, "full")[size - 1:]; ac = ac / (ac[0] + 1e-12)
        seg = ac[lo:hi + 1]; k = int(np.argmax(seg))
        if seg[k] > thr and 0 < k < len(seg) - 1:
            y0, y1, y2 = seg[k - 1], seg[k], seg[k + 1]; den = y0 - 2 * y1 + y2; fr_k = 0.5 * (y0 - y2) / den if den != 0 else 0.0
            out.append(sr / (lo + k + fr_k))
        else: out.append(0.0)
    return np.array(out)


def lpc(frame, order):
    r = np.correlate(frame, frame, "full")[len(frame) - 1:len(frame) + order]
    if r[0] <= 0: return None
    a = np.zeros(order + 1); a[0] = 1.0; err = r[0]
    for i in range(1, order + 1):
        acc = r[i] + np.dot(a[1:i], r[1:i][::-1]); k = -acc / err
        a_new = a.copy(); a_new[1:i] = a[1:i] + k * a[1:i][::-1]; a_new[i] = k; a = a_new; err *= (1 - k * k)
        if err <= 0: return None
    return a


def formants(frame, sr=SR, order=12):
    f = np.append(frame[0], frame[1:] - 0.97 * frame[:-1]) * np.hamming(len(frame))
    a = lpc(f, order)
    if a is None: return []
    r = [z for z in np.roots(a) if np.imag(z) > 0.01]
    out = []
    for z in r:
        fq = np.angle(z) * sr / (2 * np.pi); bw = -np.log(abs(z)) * sr / np.pi
        if 90 < fq < 5000 and bw < 400: out.append(fq)
    return sorted(out)


def pct(v, p): return float(np.percentile(v, p)) if len(v) else None


def study_samples(x, sr=SR):
    out = {"seconds": round(len(x) / sr, 2), "level_dbfs": round(20 * np.log10(max(float(np.sqrt(np.mean(x ** 2))), 1e-9)), 2) if len(x) else None}
    f0 = f0_track(x, sr); voiced = f0 > 0; v = f0[voiced]
    out["f0"] = {"voiced_fraction": round(float(voiced.mean()), 3) if len(f0) else 0.0}
    if len(v) >= 5:
        med = float(np.median(v)); rel = np.abs(np.diff(v)) / v[:-1]
        # TRACKER RELIABILITY (found on real recordings: a plain autocorrelation tracker jumps by octaves): share of consecutive voiced frames whose F0 ratio is ~2 or ~0.5 (within 10%)
        ratio = v[1:] / v[:-1]; octj = float(np.mean(((ratio > 1.8) & (ratio < 2.2)) | ((ratio > 0.45) & (ratio < 0.55)))) if len(ratio) else 0.0
        out["f0"]["octave_jump_share_of_voiced_steps"] = round(octj, 4)
        out["f0"].update({"median_hz": round(med, 1), "p10_hz": round(pct(v, 10), 1), "p90_hz": round(pct(v, 90), 1), "range_semitones_p10_p90": round(12 * np.log2(pct(v, 90) / pct(v, 10)), 2),
                          "frame_to_frame_relative_change_median": round(float(np.median(rel)), 4)})
    # formants + tilt on voiced, reasonably loud frames
    size, hop = int(0.025 * sr), int(0.010 * sr); F = frames(x, size, hop)
    n = min(len(F), len(f0)); F1, F2, F3 = [], [], []; tilts = []
    if n:
        rms = np.sqrt((F[:n] ** 2).mean(axis=1)); loud = rms > 0.25 * np.percentile(rms[voiced[:n]], 75) if voiced[:n].any() else np.zeros(n, bool)
        for i in np.where(voiced[:n] & loud)[0]:
            fm = formants(F[i], sr)
            if len(fm) >= 3: F1.append(fm[0]); F2.append(fm[1]); F3.append(fm[2])
            sp = np.abs(np.fft.rfft(F[i] * np.hanning(size), 1024)) ** 2 + 1e-12; fq = np.fft.rfftfreq(1024, 1 / sr); m = (fq >= 100) & (fq <= 4000)
            tilts.append(np.polyfit(np.log2(fq[m]), 10 * np.log10(sp[m]), 1)[0])
    out["formants_hz"] = {"frames_used": len(F1)}
    if len(F1) >= 5:
        for name, arr in (("F1", F1), ("F2", F2), ("F3", F3)): out["formants_hz"][name] = {"median": round(pct(arr, 50), 0), "iqr": [round(pct(arr, 25), 0), round(pct(arr, 75), 0)]}
    out["spectral_tilt_db_per_octave_median"] = round(float(np.median(tilts)), 2) if len(tilts) >= 5 else None
    # pauses + rate from the energy envelope
    env = np.sqrt((frames(x, int(0.020 * sr), int(0.010 * sr)) ** 2).mean(axis=1)) if len(x) > int(0.02 * sr) else np.zeros(0)
    if len(env):
        ref = np.percentile(env, 95) + 1e-12; quiet = 20 * np.log10(env / ref + 1e-12) < -35
        runs = []; c = 0
        for q in quiet:
            if q: c += 1
            else:
                if c: runs.append(c); c = 0
        if c: runs.append(c)
        long_runs = [r for r in runs if r >= 15]
        sm = np.convolve(env, np.ones(5) / 5, "same"); thr = 0.3 * ref
        peaks = int(sum(1 for i in range(2, len(sm) - 2) if sm[i] > thr and sm[i] > sm[i - 1] and sm[i] >= sm[i + 1] and sm[i] > sm[i - 2] and sm[i] >= sm[i + 2]))
        out["pauses"] = {"count": len(long_runs), "share_of_time": round(float(sum(long_runs)) / len(env), 3)}
        out["syllable_rate_per_s_estimate"] = round(peaks / (len(x) / sr), 2)
    out["not_computed"] = ["cycle-level jitter/shimmer", "glottal open quotient", "harmonics-to-noise ratio", "formant bandwidths", "per-vowel formant tracks", "nasality"]
    return out


def study(path):
    r = study_samples(load(path)); r["file"] = os.path.basename(path); return r


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
