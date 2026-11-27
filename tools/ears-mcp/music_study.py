#!/usr/bin/env python3
"""Music / mix study — what music-theory and mixing guides teach a person to listen for, measured from the samples (read-only; numpy only).
Sources (web, 2026-11-18; beginner blogs/study decks, NOT authoritative standards): Hoffman Academy, Soundtrap, RemNote, Fiveable (pitch = frequency, octave doubles it, A4 = 440 Hz;
scales/key = tonal centre; rhythm/tempo/meter; dynamics; timbre/"tone colour"; form = repetition/contrast); LANDR, Soundbridge, Iconcollective, Cursa (frequency balance and masking,
dynamic range = loudest vs quietest, loudness targets, digital clipping, stereo width / check in mono, boosting gain boosts the noise floor). The searches returned little on advanced
harmony/modulation/complex form, thin coverage of timbre, conflicting LUFS targets and no ITU-R BS.1770 anchor — so those are NOT computed.
Measured: dynamics (peak dBFS, RMS dB, dynamic range p95-p10, noise floor p10, clipped-sample share) | pitch-class profile + KEY by Krumhansl-Schmuckler profile correlation (a measured
correlation, not a confidence) | tempo by onset-strength autocorrelation | spectral balance (low <250 Hz / mid / high >4 kHz share) + spectral centroid (brightness) | stereo (mid/side
ratio, L/R correlation) when the file has two channels.
NOT computed: LUFS/loudness range (needs K-weighting per BS.1770), chords, meter, form/sections, timbre beyond centroid/balance, masking."""
import json, math, subprocess, sys, tempfile, os
import numpy as np

SR = 22050
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
MAJ = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
MIN = np.array([6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])


def load(path):
    """-> float array [channels, n] at 22050 Hz, via ffmpeg (fixed argv, no shell)."""
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "x.raw")
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", path, "-f", "f32le", "-acodec", "pcm_f32le", "-ar", str(SR), "-ac", "2", "-y", out], check=True, timeout=120)
        a = np.fromfile(out, dtype="<f4").reshape(-1, 2).T.astype(np.float64)
    return a


def db(x):
    return 20 * math.log10(max(x, 1e-9))


def study_samples(left, right=None, stereo=False):
    mono = left if right is None else (left + right) / 2
    n = len(mono)
    hop = SR // 20
    frames = max(1, n // hop)
    rms = np.array([math.sqrt(float(np.mean(mono[i * hop:(i + 1) * hop] ** 2))) for i in range(frames)])
    rdb = np.array([db(r) for r in rms])
    active = rdb > -70
    peak = float(np.max(np.abs(np.stack([left] + ([right] if right is not None else [])))))
    clipped = float(np.mean(np.abs(left) >= 0.999)) if n else 0.0
    out = {
        "seconds": round(n / SR, 2),
        "dynamics": {"peak_dbfs": round(db(peak), 2), "rms_db": round(db(math.sqrt(float(np.mean(mono ** 2)))), 2),
                     "dynamic_range_db": round(float(np.percentile(rdb[active], 95) - np.percentile(rdb[active], 10)), 2) if active.any() else 0.0,
                     "noise_floor_db": round(float(np.percentile(rdb, 10)), 2), "clipped_share": round(clipped, 5)},
    }
    # spectrum + chroma (4096-point frames, 50% overlap)
    N, H = 4096, 2048
    win = np.hanning(N)
    freqs = np.fft.rfftfreq(N, 1 / SR)
    chroma = np.zeros(12)
    bands = np.zeros(3)
    cent_num = cent_den = 0.0
    for s in range(0, max(1, n - N), H):
        seg = mono[s:s + N]
        if len(seg) < N:
            seg = np.pad(seg, (0, N - len(seg)))
        mag = np.abs(np.fft.rfft(seg * win))
        e = mag ** 2
        bands += [e[freqs < 250].sum(), e[(freqs >= 250) & (freqs < 4000)].sum(), e[freqs >= 4000].sum()]
        cent_num += float((freqs * e).sum()); cent_den += float(e.sum())
        sel = (freqs >= 55) & (freqs <= 2000)
        pc = (np.round(12 * np.log2(freqs[sel] / 440.0)).astype(int) + 9) % 12   # C=0 ... A=9
        np.add.at(chroma, pc, mag[sel])
    tot = bands.sum() or 1.0
    out["spectrum"] = {"low_share": round(bands[0] / tot, 3), "mid_share": round(bands[1] / tot, 3), "high_share": round(bands[2] / tot, 3), "centroid_hz": round(cent_num / cent_den, 1) if cent_den else 0.0}
    # key
    if chroma.sum() > 0:
        c = chroma / chroma.sum()
        best = None
        for tonic in range(12):
            for mode, prof in (("major", MAJ), ("minor", MIN)):
                r = float(np.corrcoef(c, np.roll(prof, tonic))[0, 1])
                if best is None or r > best[0]:
                    best = (r, tonic, mode)
        out["key"] = {"key": f"{NAMES[best[1]]} {best[2]}", "profile_correlation": round(best[0], 3), "pitch_class_profile": {NAMES[i]: round(float(c[i]), 3) for i in range(12)}}
    # tempo: spectral-flux onset envelope on a FINE hop (512 -> ~43 frames/s; the first version used the 2048 hop, ~10.8 frames/s, and read 107.7 BPM for a true 100),
    # autocorrelation, parabolic interpolation of the peak
    N2, H2 = 2048, 512
    win2 = np.hanning(N2)
    prev2 = None
    flux = []
    for s0 in range(0, max(1, n - N2), H2):
        seg = mono[s0:s0 + N2]
        if len(seg) < N2:
            seg = np.pad(seg, (0, N2 - len(seg)))
        mg = np.abs(np.fft.rfft(seg * win2))
        if prev2 is not None:
            flux.append(float(np.sum(np.maximum(mg - prev2, 0))))
        prev2 = mg
    if len(flux) > 80:
        f = np.array(flux) - np.mean(flux)
        ac = np.correlate(f, f, "full")[len(f) - 1:]
        fps = SR / H2
        lo, hi = int(fps * 60 / 180), int(fps * 60 / 60)
        if hi < len(ac) - 1 and ac[0] > 0:
            lag = lo + int(np.argmax(ac[lo:hi + 1]))
            y0, y1, y2 = ac[lag - 1], ac[lag], ac[lag + 1]
            den = (y0 - 2 * y1 + y2)
            frac = 0.5 * (y0 - y2) / den if den != 0 else 0.0
            bpm = 60 * fps / (lag + frac)
            # octave ambiguity (found by testing: a 120 BPM pattern read as 60): the double / half are reported as alternatives, not hidden
            alts = [round(b, 1) for b in (bpm * 2, bpm / 2) if 60 <= b <= 200]
            out["tempo"] = {"bpm": round(bpm, 1), "alternatives_double_or_half": alts, "autocorr_peak_ratio": round(float(ac[lag] / ac[0]), 3)}
    if stereo and right is not None:
        m, sd = (left + right) / 2, (left - right) / 2
        corr = float(np.corrcoef(left, right)[0, 1]) if np.std(left) > 0 and np.std(right) > 0 else 1.0
        out["stereo"] = {"side_to_mid_db": round(db(math.sqrt(float(np.mean(sd ** 2)))) - db(math.sqrt(float(np.mean(m ** 2)))), 2), "lr_correlation": round(corr, 3)}
    out["not_computed"] = ["chord extensions / inversions (triads only)", "meter beyond 3-vs-4 grouping", "section LABELS (only boundaries)", "timbre beyond centroid and balance", "masking"]
    return out


# ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
# ADDED 2026-11-18 (review pass): LUFS per ITU-R BS.1770, chords, meter, sections. Each has a known-answer test in test_music_study.py. Sources for these are still the same teaching pages (they name
# loudness, chords, meter and form as vocabulary but give NO algorithm); the algorithms are the published standards / textbook methods, stated here, not guide-derived.
# ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
K1_B = np.array([1.53512485958697, -2.69169618940638, 1.19839281085285]); K1_A = np.array([1.0, -1.69065929318241, 0.73248077421585])   # BS.1770 stage 1 (shelf), 48 kHz
K2_B = np.array([1.0, -2.0, 1.0]); K2_A = np.array([1.0, -1.99004745483398, 0.99007225036621])                                      # BS.1770 stage 2 (high-pass), 48 kHz


def biquad(b, a, x):
    # REAL-DATA FIX (2026-11-18): the pure-Python loop below took 49 s for 123 s of real audio (23 million iterations); scipy's lfilter is the same difference equation in C. The loop stays as
    # the fallback when scipy is not installed and as the reference in the tests.
    try:
        from scipy.signal import lfilter
        return lfilter(b, a, x)
    except ImportError:
        return biquad_python(b, a, x)


def biquad_python(b, a, x):
    y = np.zeros_like(x); z1 = z2 = 0.0
    for i, v in enumerate(x):   # direct form II transposed
        o = b[0] * v + z1
        z1 = b[1] * v - a[1] * o + z2
        z2 = b[2] * v - a[2] * o
        y[i] = o
    return y


def lufs(channels, fs=48000):
    """integrated loudness (BS.1770-4: K-weighting, 400 ms blocks with 75 % overlap, absolute gate -70 LUFS, relative gate -10 LU) and loudness range (EBU 3342-style, 3 s blocks, relative gate -20 LU, 10th-95th percentile).
    channels: list of float arrays at 48 kHz (L, R). Only valid at 48 kHz (the stage coefficients are 48 kHz)."""
    assert fs == 48000, "BS.1770 coefficients are for 48 kHz"
    w = [biquad(K2_B, K2_A, biquad(K1_B, K1_A, np.asarray(c, float))) for c in channels]
    def blocks(sec, overlap):
        n, step = int(sec * fs), int(sec * fs * (1 - overlap)); out = []
        for s0 in range(0, len(w[0]) - n + 1, step): out.append(sum(float(np.mean(ch[s0:s0 + n] ** 2)) for ch in w))
        return np.array(out)
    def l(z): return -0.691 + 10 * np.log10(np.maximum(z, 1e-12))
    z = blocks(0.4, 0.75)
    if z.size == 0: return {"integrated_lufs": None, "loudness_range_lu": None}
    g1 = z[l(z) > -70]
    if g1.size == 0: return {"integrated_lufs": None, "loudness_range_lu": None}
    rel = l(g1.mean()) - 10
    g2 = g1[l(g1) > rel]
    integrated = float(l(g2.mean()))
    st = blocks(3.0, 2 / 3)
    lra = None
    if st.size:
        s1 = st[l(st) > -70]
        if s1.size:
            s2 = s1[l(s1) > l(s1.mean()) - 20]
            if s2.size > 1: lra = float(np.percentile(l(s2), 95) - np.percentile(l(s2), 10))
    return {"integrated_lufs": round(integrated, 2), "loudness_range_lu": round(lra, 2) if lra is not None else None}


def lufs_ffmpeg(path):
    """integrated loudness and LRA through ffmpeg's `ebur128` filter (an independent BS.1770 / EBU R128 implementation; fast on real files). test_music_study.py cross-checks `lufs()` against it."""
    r = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", path, "-af", "ebur128=framelog=quiet", "-f", "null", "-"], capture_output=True, text=True, timeout=300)
    import re
    i = re.search(r"\n\s*I:\s+(-?[0-9.]+)\s+LUFS", r.stderr); l = re.search(r"LRA:\s+(-?[0-9.]+)\s+LU", r.stderr)
    return {"integrated_lufs": float(i.group(1)) if i else None, "loudness_range_lu": float(l.group(1)) if l else None, "source": "ffmpeg ebur128"}


def chroma_series(mono, N=4096, H=2048):
    win = np.hanning(N); freqs = np.fft.rfftfreq(N, 1 / SR); sel = (freqs >= 55) & (freqs <= 2000)
    pc = (np.round(12 * np.log2(freqs[sel] / 440.0)).astype(int) + 9) % 12
    out = []
    for s0 in range(0, max(1, len(mono) - N), H):
        seg = mono[s0:s0 + N]
        if len(seg) < N: seg = np.pad(seg, (0, N - len(seg)))
        c = np.zeros(12); np.add.at(c, pc, np.abs(np.fft.rfft(seg * win))[sel]); out.append(c)
    return np.array(out), H / SR


def chords(mono, seg_s=0.5):
    ch, hop = chroma_series(mono)
    per = max(1, int(seg_s / hop)); res = []
    tmpl = {}
    for root in range(12):
        for q, iv in (("maj", (0, 4, 7)), ("min", (0, 3, 7))):
            t = np.zeros(12); t[[(root + i) % 12 for i in iv]] = 1.0; tmpl[f"{NAMES[root]}{'' if q == 'maj' else 'm'}"] = t
    for i in range(0, len(ch), per):
        c = ch[i:i + per].sum(0)
        if c.sum() <= 0: lab = "N"
        else:
            sc = {k: float(np.corrcoef(c, t)[0, 1]) for k, t in tmpl.items()}
            k = max(sc, key=sc.get); lab = k if sc[k] > 0.6 else "N"
        res.append((i * hop, lab))
    out = []
    for t0, lab in res:
        if out and out[-1]["chord"] == lab: out[-1]["end_s"] = round(t0 + seg_s, 2)
        else: out.append({"start_s": round(t0, 2), "end_s": round(t0 + seg_s, 2), "chord": lab})
    return out


def meter(flux, fps, bpm_candidates):
    """bar length from the onset envelope: compare autocorrelation at 3 and 4 beats (and 6 / 8) for each tempo candidate; reports the better-supported grouping or 'ambiguous'."""
    f = np.asarray(flux, float) - np.mean(flux); ac = np.correlate(f, f, "full")[len(f) - 1:]
    best = None
    for bpm in bpm_candidates:
        beat = 60.0 * fps / bpm
        def at(k):
            i = int(round(k * beat)); return float(ac[i]) if i < len(ac) else 0.0
        s3, s4 = at(3), at(4)
        sc = max(s3, s4)
        if best is None or sc > best[0]: best = (sc, bpm, s3, s4)
    if best is None or best[0] <= 0: return {"grouping": "unknown"}
    _, bpm, s3, s4 = best
    g = "3 beats per bar" if s3 > 1.1 * s4 else "4 beats per bar" if s4 > 1.1 * s3 else "ambiguous (3 vs 4 within 10 %)"
    return {"grouping": g, "assumed_bpm": round(bpm, 1), "autocorr_3_beats": round(s3, 1), "autocorr_4_beats": round(s4, 1)}


def sections(mono, win_s=4.0):
    ch, hop = chroma_series(mono)
    k = max(2, int(win_s / hop)); nov = np.zeros(len(ch))
    for i in range(k, len(ch) - k):
        a, b = ch[i - k:i].mean(0), ch[i:i + k].mean(0)
        nov[i] = 1 - float(np.corrcoef(a, b)[0, 1]) if a.std() > 0 and b.std() > 0 else 0.0
    peaks = [i for i in range(1, len(nov) - 1) if nov[i] > 0.25 and nov[i] >= nov[i - 1] and nov[i] >= nov[i + 1]]
    out = []
    for i in sorted(peaks, key=lambda i: -nov[i]):
        if all(abs(i - j) > k for j in out): out.append(i)
    return {"boundaries_s": sorted(round(i * hop, 2) for i in out), "method": "chroma novelty, 4 s windows, threshold 0.25 (project choice)"}


def study(path):
    a = load(path)
    stereo = not np.allclose(a[0], a[1], atol=1e-6)
    r = study_samples(a[0], a[1] if stereo else None, stereo)
    r["file"] = os.path.basename(path)
    r["source_was_stereo"] = bool(stereo)
    mono = (a[0] + a[1]) / 2
    # 2026-11-27: chords + sections are measured by the NATIVE audio engine (AnalyzeMusic; ported from the functions below). The Python
    # chords() / sections() stay as the PARITY REFERENCE (legacy rule: kept for comparison until the native run is recorded), reported
    # beside the native values, never in their place.
    nm = native_music(path)
    r["chords"] = nm.get("chords"); r["sections"] = nm.get("sections")
    if nm.get("error"): r["native_music_error"] = nm["error"]
    r["parity_reference_python"] = {"chords": chords(mono), "sections": sections(mono), "status": "PARITY REFERENCE ONLY (legacy Python measurement)"}
    r["loudness"] = native_loudness(path)   # EDITED 2026-11-25: the NATIVE audio engine's BS.1770-4 integrated loudness (any sample rate) replaces ffmpeg's ebur128
    return r


def native_music(path):
    """Chords + section boundaries from the audio PIPELINE (`AnalyzeMusic`, chords_from_chroma / sections_from_chroma); an absent value
    comes back with the engine's reason, never an empty list pretending to be a measurement."""
    import subprocess
    binp = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
    p = subprocess.run([binp, "--input", json.dumps({"action": {"type": "AnalyzeMusic", "audio_data": {"FilePath": path}, "extract_beats": True, "extract_chords": True}})], capture_output=True, text=True, timeout=86400)
    try: j = json.loads(p.stdout)
    except Exception: return {"error": f"native audio engine returned no JSON: {(p.stderr or p.stdout)[:300]}"}
    if not j.get("success"): return {"error": j.get("error")}
    res = j.get("result") or {}; absent = res.get("absent") or {}
    out = {"engine": "audio pipeline AnalyzeMusic"}
    for k in ("chords", "sections"):
        out[k] = res.get(k) if res.get(k) else {"value": None, "absent_reason": absent.get(k, "not reported")}
    return out


def native_loudness(path):
    """Integrated loudness from the audio PIPELINE (`Analyze` → `loudness_lufs`, BS.1770-4 K-weighting derived for any sample rate, -70 / -10 LU gating); when the engine
    reports the value ABSENT (e.g. no 400 ms block above the absolute gate) the reason is returned, never 0.0. Loudness RANGE (LRA, EBU Tech 3342) comes from the same engine (2026-11-26).
    ffmpeg's ebur128 (`lufs_ffmpeg`) and the in-repo `lufs()` stay ONLY as parity references in the tests."""
    import subprocess
    binp = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
    p = subprocess.run([binp, "--input", json.dumps({"action": {"type": "Analyze", "audio_data": {"FilePath": path}}})], capture_output=True, text=True, timeout=1800)
    try: j = json.loads(p.stdout)
    except Exception: return {"error": f"native audio engine returned no JSON: {(p.stderr or p.stdout)[:300]}"}
    if not j.get("success"): return {"error": j.get("error")}
    res = j.get("result") or {}; absent = (res.get("absent") or (res.get("metadata") or {}).get("absent") or {})
    md = res.get("metadata") or {}   # 2026-11-26: the engine now measures the loudness RANGE too (EBU Tech 3342) — value or its absent reason
    lra = {"loudness_range_lu": md.get("loudness_range_lu")} if "loudness_range_lu" in md else {"loudness_range_lu": None, "loudness_range_absent_reason": absent.get("loudness_range_lu", "not reported by the engine")}
    if "loudness_lufs" in absent: return {"integrated_lufs": None, "absent_reason": absent["loudness_lufs"], "engine": "audio pipeline (BS.1770-4 / EBU Tech 3342)", **lra}
    return {"integrated_lufs": res.get("loudness_lufs"), "engine": "audio pipeline (BS.1770-4 / EBU Tech 3342)", **lra}


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
