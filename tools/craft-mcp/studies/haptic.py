"""Haptic study — what haptics references teach a person to check, measured from a drive or response waveform (NPZ: signal [real], fs Hz; optional 'step': 1 when the signal is a step response; numpy).
Sources (web, 2026-11-18; MDPI Sensors 21(2):592, Purdue Martinez-Tan-Cholewiak 2022, NSF PAR 10324663, arXiv 2502.04569, a simulator page, UXPA): detection threshold depends on frequency, amplitude, waveform, duration and
contact area, shape of the stimulator and body site; the Zwislocki-Verrillo result: threshold drops ~3 dB when duration doubles; high-amplitude low-frequency stimuli feel more intense than the reverse; ERM motors couple frequency
and amplitude while LRAs give more independent amplitude control in a narrow band (one simulator page: ERM = broadband but slow, LRA = tuned and fast — secondary source); a wearable-glove LRA prototype measured a 10-90 % rise / fall
time of about 44 ms; narrowband tactors can render broadband effects within the skin's spatial resolution. The searches returned NOTHING on 1 kHz force-feedback bandwidth or haptic loop stability / passivity — so no
update-rate threshold is judged here; the rate is only reported.
Measured: sample rate, duration, RMS and peak amplitude, dominant frequency, spectral spread (-3 dB band around the peak), envelope 10-90 % rise time and fall time (the guide's measurement), crest factor.
NOT computed: perceptual thresholds per body site, subjective intensity, latency end-to-end, loop stability / passivity, actuator identification (ERM vs LRA)."""
import math
import numpy as np


def study_signal(x, fs):
    x = np.asarray(x, float)
    sp = np.abs(np.fft.rfft(x * np.hanning(len(x)))); f = np.fft.rfftfreq(len(x), 1 / fs)
    k = int(np.argmax(sp[1:])) + 1
    above = f[sp >= sp[k] / math.sqrt(2)]
    # envelope: rectified, smoothed over ~ 2 periods of the dominant frequency
    w = max(3, int(2 * fs / max(f[k], 1.0)))
    env = np.convolve(np.abs(x), np.ones(w) / w, mode="same")
    peak = float(env.max()); t = np.arange(len(x)) / fs
    up = np.nonzero(env >= 0.1 * peak)[0]; up9 = np.nonzero(env >= 0.9 * peak)[0]
    rise = float(t[up9[0]] - t[up[0]]) if up.size and up9.size else None
    last10 = up[-1] if up.size else None; last90 = up9[-1] if up9.size else None
    fall = float(t[last10] - t[last90]) if (last10 is not None and last90 is not None and last10 > last90) else None
    return {"fs": fs, "seconds": round(len(x) / fs, 4), "rms": round(float(np.sqrt(np.mean(x ** 2))), 5), "peak": round(float(np.abs(x).max()), 5), "crest_factor": round(float(np.abs(x).max() / (np.sqrt(np.mean(x ** 2)) + 1e-30)), 3),
            "dominant_frequency_hz": round(float(f[k]), 2), "minus3db_band_hz": [round(float(above.min()), 1), round(float(above.max()), 1)], "envelope_rise_10_90_s": round(rise, 4) if rise is not None else None, "envelope_fall_90_10_s": round(fall, 4) if fall is not None else None}


def study(path):
    z = np.load(path)
    r = study_signal(z["signal"], float(z["fs"]))
    r["not_computed"] = ["perceptual thresholds per body site", "subjective intensity", "end-to-end latency", "loop stability / passivity (no sourced criterion found)", "actuator identification"]
    return r
