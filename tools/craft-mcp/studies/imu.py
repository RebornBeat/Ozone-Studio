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
    gn = np.linalg.norm(Gy - np.median(Gy, 0), axis=1)
    static = gn < 5 * (np.median(gn) + 1e-9) + 0.02
    # static = whole-record when the gyro is quiet; otherwise only the quiet samples
    Gs, As = Gy[static], A[static]
    bias = Gs.mean(0); am = float(np.linalg.norm(As.mean(0)))
    g = As.mean(0); roll = math.degrees(math.atan2(g[1], g[2])); pitch = math.degrees(math.atan2(-g[0], math.hypot(g[1], g[2])))
    taus = [0.01 * 2 ** k for k in range(0, 12)]
    ad = allan(Gs[:, 2] - Gs[:, 2].mean() if False else Gs[:, 0], fs, taus)
    pts = [(tau, v) for tau, v in zip(taus, ad) if v]
    slope = None
    if len(pts) >= 4:
        a, b = pts[1], pts[4]; slope = math.log(b[1] / a[1]) / math.log(b[0] / a[0])
    sat = {ax: float(np.mean(np.abs(np.asarray(d[ax])) >= np.abs(np.asarray(d[ax])).max() * 0.999)) for ax in ("ax", "ay", "az", "gx", "gy", "gz")}
    return {"samples": int(len(t)), "sample_rate_hz": round(fs, 3), "timing_jitter_cv": round(float(dt.std() / med), 4), "dropped_samples": int((dt > 1.5 * med).sum()), "static_share": round(float(static.mean()), 3),
            "gyro_bias_rad_s": [round(float(x), 5) for x in bias], "gyro_noise_density_rad_s_per_rthz": [round(float(Gs[:, i].std() / math.sqrt(fs / 2)), 6) for i in range(3)],
            "accel_magnitude_at_rest": round(am, 4), "accel_magnitude_error_vs_g": round(am - G, 4), "roll_deg_if_static": round(roll, 2), "pitch_deg_if_static": round(pitch, 2),
            "allan_gyro_x": {"taus_s": [round(p[0], 3) for p in pts], "deviation": [float(f"{p[1]:.3e}") for p in pts], "short_tau_slope": round(slope, 3) if slope is not None else None, "minimum_deviation": float(f"{min(p[1] for p in pts):.3e}") if pts else None},
            "saturation_share_at_extreme": {k: round(v, 4) for k, v in sat.items()}}


def study(path):
    r = study_data(load(path))
    r["not_computed"] = ["accel bias vs tilt separation", "axis non-orthogonality calibration", "sensor-fusion quality", "dead-reckoning drift", "temperature effects"]
    return r
