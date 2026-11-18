"""Sonar study — what sonar primers teach a person to compute, measured from a received signal (NPZ: signal [real], fs Hz, pulse [real, the transmitted pulse], optional c m/s; numpy).
Sources (web, 2026-11-18; the first broad search returned NOTHING usable — fish-finder hobby pages and code-quality products — so two narrower searches were made): DOSITS "Detection Threshold for Sonar"
(active signal excess SE = SL - 2TL + TS - NL - DT; SE is the SNR margin over the detection threshold), the R `sonar` package docs citing Waite "Sonar for Practising Engineers", tpub.com (SE = 0 is about 50 %
detection), Munafo "The SONAR equations" (inputs: source level, spreading, absorption, reflection losses, ambient noise, receiver); side-scan: USGS Cat Island processing notes, par.nsf.gov bedform-shadow paper, DTIC
ADA393168, UNH CCOM geometric corrections (slant range -> ground range, shadow length gives object height by similar triangles, TVG / beam-pattern radiometric correction, dark = finer sediment). The searches did NOT give worked
spreading / absorption values, so the transmission-loss helper (20 log10 r + alpha r) is the standard textbook form NOT confirmed by those pages.
Measured: matched-filter echo detection against the transmitted pulse -> echo times, ranges R = c t / 2 (default c = 1500 m/s), pulse bandwidth and range resolution c / (2B), peak-to-median level | helpers: active
signal excess, slant->ground range sqrt(s^2 - a^2), object height from shadow h = a s / (g + s).
NOT computed: bathymetry-based geometric correction, TVG / beam-pattern gain correction, bottom tracking, beamforming, seabed classification, passive sonar."""
import math
import numpy as np


def signal_excess(sl, tl_one_way, ts, nl, dt):
    return sl - 2 * tl_one_way + ts - nl - dt


def transmission_loss(r_m, alpha_db_per_m=0.0):
    return 20 * math.log10(r_m) + alpha_db_per_m * r_m


def ground_range(slant, altitude):
    return math.sqrt(max(slant * slant - altitude * altitude, 0.0))


def object_height(altitude, ground_range_to_object, shadow_length):
    return altitude * shadow_length / (ground_range_to_object + shadow_length)


def study_signal(sig, pulse, fs, c=1500.0):
    mf = np.correlate(sig, pulse, "valid")
    env = np.abs(np.fft.ifft(np.fft.fft(np.pad(mf, (0, len(mf))) ) * (np.arange(2 * len(mf)) < len(mf)) * 2))[:len(mf)]   # analytic envelope
    med = float(np.median(env)) or 1e-30
    thr = 8.0 * med
    peaks = []
    guard = int(0.003 * fs) + 1
    order = np.argsort(-env)
    taken = np.zeros(len(env), bool)
    for i in order:
        if env[i] < thr or len(peaks) >= 10: break
        if taken[max(0, i - guard):i + guard + 1].any(): continue
        taken[i] = True; peaks.append(int(i))
    peaks.sort()
    spec = np.abs(np.fft.rfft(pulse)) ** 2; f = np.fft.rfftfreq(len(pulse), 1 / fs)
    keep = f[spec > 0.1 * spec.max()]
    B = float(keep.max() - keep.min()) if keep.size else 0.0
    return {"fs": fs, "sound_speed_m_s": c, "pulse_bandwidth_hz": round(B, 1), "range_resolution_m": round(c / (2 * B), 4) if B else None,
            "echoes": [{"time_s": round(i / fs, 6), "range_m": round(c * (i / fs) / 2, 3), "peak_to_median_db": round(float(20 * math.log10(env[i] / med)), 1)} for i in peaks]}


def study(path):
    z = np.load(path)
    r = study_signal(z["signal"], z["pulse"], float(z["fs"]), float(z["c"]) if "c" in z else 1500.0)
    r["not_computed"] = ["bathymetry-based geometric correction", "TVG / beam-pattern gain correction", "bottom tracking", "beamforming", "seabed classification", "passive sonar"]
    return r
