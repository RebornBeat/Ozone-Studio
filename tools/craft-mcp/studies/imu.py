"""IMU study — what inertial-sensor references teach a person to check, measured from a recording (CSV with header t,ax,ay,az,gx,gy,gz — SI units, t in seconds; or NPZ with the same keys; numpy).
Sources (web, 2026-11-18; arXiv 1704.06053 "Using Inertial Sensors for Position and Orientation Estimation", an Allan-variance ROS package, Sensors 2024 and SciTePress calibration papers, SBG note): the noise model is
additive white noise plus a slowly varying BIAS; ALLAN DEVIATION plotted against cluster time: white noise = slope -1/2 at short tau, departure at long tau = bias drift, BIAS INSTABILITY = the lowest point of the
flat region; angle/velocity random walk from the short-tau region; a GYRO bias is easy to estimate (hold it still) while an ACCEL bias is confounded with a table that is not level; low-cost IMUs need calibration for
non-orthogonal axes; calibration depends on detecting static intervals well. The searches returned little on sampling rate, gravity compensation, complementary filters or data-quality checks (those checks below are generic).
Measured: sample rate and timing jitter, dropped samples (dt > 1.5 x median) | static intervals (gyro norm small) | at rest: gyro bias per axis, accel magnitude vs 9.80665, roll / pitch from the gravity vector (valid only
when static), gyro noise density | overlapping Allan deviation of the gyro (static part): short-tau slope, white-noise level, minimum (bias-instability estimate) | saturation (repeated extreme values).
NOT computed: accel-bias separation from tilt, axis non-orthogonality calibration, sensor fusion (complementary / Kalman) quality, drift in dead-reckoned position, temperature effects."""
import math
import numpy as np

G = 9.80665


def load(path):
    if path.endswith(".npz"):
        z = np.load(path); return {k: z[k] for k in ("t", "ax", "ay", "az", "gx", "gy", "gz")}
    a = np.genfromtxt(path, delimiter=",", names=True)
    return {k: a[k] for k in ("t", "ax", "ay", "az", "gx", "gy", "gz")}


def allan(x, fs, taus):
    out = []
    for tau in taus:
        m = int(round(tau * fs))
        if m < 1 or 2 * m >= len(x): out.append(None); continue
        c = np.cumsum(np.insert(x, 0, 0.0)); avg = (c[m:] - c[:-m]) / m           # overlapping averages
        d = avg[m:] - avg[:-m]
        out.append(float(math.sqrt(0.5 * np.mean(d ** 2))))
    return out


def study_data(d):
    t = np.asarray(d["t"], float); dt = np.diff(t); med = float(np.median(dt)); fs = 1.0 / med
    A = np.stack([d["ax"], d["ay"], d["az"]], 1).astype(float); Gy = np.stack([d["gx"], d["gy"], d["gz"]], 1).astype(float)
    # STATIC detection, rebuilt on REAL data (UCI HAR smartphone recordings, 2026-11-18): the first version was RELATIVE to the recording (gyro norm < 5 x its own median + 0.02), so a recording
    # that is ALL motion (real walking) was called 100 % static. Now a sample is static only when, over a 0.5 s window, the gyro rate is absolutely small (mean norm < 0.05 rad/s ~ 2.9 deg/s) AND the
    # acceleration magnitude is steady (std < 0.35 m/s^2). A recording with no static samples reports it, and the at-rest quantities are NOT computed (None) instead of averaging over motion.
    gn = np.linalg.norm(Gy, axis=1); an_ = np.linalg.norm(A, axis=1)
    w = max(3, int(round(0.5 * fs)))
    cs = np.cumsum(np.insert(gn, 0, 0.0)); gmean = (cs[w:] - cs[:-w]) / w
    ca = np.cumsum(np.insert(an_, 0, 0.0)); ca2 = np.cumsum(np.insert(an_ ** 2, 0, 0.0))
    am_w = (ca[w:] - ca[:-w]) / w; astd = np.sqrt(np.maximum((ca2[w:] - ca2[:-w]) / w - am_w ** 2, 0.0))
    ok_w = (gmean < 0.05) & (astd < 0.35)
    static = np.zeros(len(gn), bool)
    for i in np.nonzero(ok_w)[0]: static[i:i + w] = True
    if static.sum() >= max(10, w):
        Gs, As = Gy[static], A[static]
        bias = Gs.mean(0); am = float(np.linalg.norm(As.mean(0)))
        g = As.mean(0); roll = math.degrees(math.atan2(g[1], g[2])); pitch = math.degrees(math.atan2(-g[0], math.hypot(g[1], g[2])))
    else:
        Gs = As = None; bias = None; am = None; roll = pitch = None
    # MOTION rhythm (REAL-DATA ADDITION): for a recording that is mostly moving, the dominant frequency of the acceleration magnitude in 0.3-6 Hz (real walking: gait cadence, ~1.5-2.5 Hz)
    motion_hz = None
    if static.mean() < 0.5 and len(an_) >= int(4 * fs):
        x = an_ - an_.mean(); sp = np.abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2; fr = np.fft.rfftfreq(len(x), 1.0 / fs); m = (fr >= 0.3) & (fr <= 6.0)
        if m.any(): motion_hz = round(float(fr[m][np.argmax(sp[m])]), 2)
    # ALLAN taus from the ACTUAL sample period (the first version used 0.01 s * 2^k regardless of rate: on a 50 Hz recording the first tau, 0.01 s, is shorter than one sample and its value duplicated the next)
    taus = [(1.0 / fs) * 2 ** k for k in range(0, 14)]
    ad = allan(Gs[:, 0], fs, taus) if Gs is not None else [None] * len(taus)
    pts = [(tau, v) for tau, v in zip(taus, ad) if v]
    slope = None
    if len(pts) >= 4:
        a, b = pts[1], pts[4]; slope = math.log(b[1] / a[1]) / math.log(b[0] / a[0])
    sat = {ax: float(np.mean(np.abs(np.asarray(d[ax])) >= np.abs(np.asarray(d[ax])).max() * 0.999)) for ax in ("ax", "ay", "az", "gx", "gy", "gz")}
    return {"samples": int(len(t)), "motion_dominant_hz_0p3_to_6": motion_hz, "sample_rate_hz": round(fs, 3), "timing_jitter_cv": round(float(dt.std() / med), 4), "dropped_samples": int((dt > 1.5 * med).sum()), "static_share": round(float(static.mean()), 3),
            "gyro_bias_rad_s": [round(float(x), 5) for x in bias] if bias is not None else None, "gyro_noise_density_rad_s_per_rthz": [round(float(Gs[:, i].std() / math.sqrt(fs / 2)), 6) for i in range(3)] if Gs is not None else None,
            "accel_magnitude_at_rest": round(am, 4) if am is not None else None, "accel_magnitude_error_vs_g": round(am - G, 4) if am is not None else None, "roll_deg_if_static": round(roll, 2) if roll is not None else None, "pitch_deg_if_static": round(pitch, 2) if pitch is not None else None,
            "allan_gyro_x": {"taus_s": [round(p[0], 3) for p in pts], "deviation": [float(f"{p[1]:.3e}") for p in pts], "short_tau_slope": round(slope, 3) if slope is not None else None, "minimum_deviation": float(f"{min(p[1] for p in pts):.3e}") if pts else None},
            "saturation_share_at_extreme": {k: round(v, 4) for k, v in sat.items()}}


def study(path):
    r = study_data(load(path))
    r["not_computed"] = ["accel bias vs tilt separation", "axis non-orthogonality calibration", "sensor-fusion quality", "dead-reckoning drift", "temperature effects"]
    return r
