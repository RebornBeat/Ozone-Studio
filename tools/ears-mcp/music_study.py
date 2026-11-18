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
    out["not_computed"] = ["LUFS / loudness range (K-weighting, ITU-R BS.1770)", "chords", "meter", "form / sections", "timbre beyond centroid and balance", "masking"]
    return out


def study(path):
    a = load(path)
    stereo = not np.allclose(a[0], a[1], atol=1e-6)
    r = study_samples(a[0], a[1] if stereo else None, stereo)
    r["file"] = os.path.basename(path)
    r["source_was_stereo"] = bool(stereo)
    return r


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
