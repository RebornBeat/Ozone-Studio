"""Control from RAW input/output data (REAL-DATA ADDITION, 2026-11-18). The control study (studies/ctrl.py) needs a transfer function; real control data arrives as measured u(t), y(t). Found on the REAL Coupled
Electric Drives benchmark (Wigren & Schoukens 2017, Uppsala University; two coupled motors with friction): linear ARX models explain only 2-28 % of the HELD-OUT data (free-run fit), because the rig is
nonlinear — so a transfer function identified from it would be misleading, and the study must say so instead of presenting one.
Input NPZ: u, y (1-D), ts (sample period s); optional u_val / y_val (a held-out record). Measured:
  * linearity check: least-squares ARX(na, nb) fits (na, nb in 1..3, one-sample delay) on the first record; the BEST free-run fit (%) on the held-out record = 100 (1 - |y - y_hat| / |y - mean y|); a
    linear description is flagged weak below 50 %, strong above 90 %;
  * measured STEP responses straight from the data: every input change larger than 5 % of the input range followed by >= 8 constant samples; per step the settled gain (output change / input change, taken over
    the last 3 samples), the 10-90 % rise time (interpolated, only when the output moves >= 80 % of its final change within the segment) and the sign; the SPREAD of the settled gain across steps (coefficient of
    variation) is the nonlinearity evidence a single transfer function cannot express;
  * noise floor: the residual std of the best fit.
NOT computed: nonlinear model structures (Hammerstein-Wiener, state space), frequency response, closed-loop identification, delays beyond one sample."""
import numpy as np


def _fit(u, y, na, nb):
    n0 = max(na, nb); R = []; T = []
    for k in range(n0, len(y)):
        R.append([-y[k - i] for i in range(1, na + 1)] + [u[k - i] for i in range(1, nb + 1)]); T.append(y[k])
    th, *_ = np.linalg.lstsq(np.array(R), np.array(T), rcond=None)
    return th


def _sim(th, u, na, nb, y_init):
    n0 = max(na, nb); y = np.zeros(len(u)); y[:n0] = y_init[:n0]
    for k in range(n0, len(u)):
        y[k] = sum(-th[i] * y[k - 1 - i] for i in range(na)) + sum(th[na + i] * u[k - 1 - i] for i in range(nb))
    return y


def _fitpct(y, yh):
    d = np.linalg.norm(y - y.mean())
    return float(100 * (1 - np.linalg.norm(y - yh) / d)) if d > 0 else 0.0


def measured_steps(u, y, ts, min_hold=8, min_rel_step=0.05):
    """Input steps from the data. A step is SETTLED only when, within its hold, the output changed by < 5 % of the step response between the last two triplets of samples — a first version took the
    last samples of ANY hold as the "settled" gain and, on a synthetic first-order system held for 1.6 time constants, reported gain 1.49 for a true 2 (found by the linear-contrast test); the real
    Coupled Electric Drives steps are held only 0.1-0.3 s, so most of them are not settled either. Only settled steps give gain / rise time; the counts are reported."""
    rng = float(u.max() - u.min()) or 1.0
    ch = np.nonzero(np.abs(np.diff(u)) > min_rel_step * rng)[0] + 1
    out = []; unsettled = 0
    for a, b in zip(ch, list(ch[1:]) + [len(u)]):
        if b - a < min_hold: continue
        du = float(u[a] - u[a - 1]); y0 = float(np.mean(y[max(0, a - 2):a]))
        seg = y[a:b]; yf = float(np.mean(seg[-3:])); dy = yf - y0
        moved = abs(dy) > 5 * float(np.std(np.diff(y)) + 1e-12)
        settled = len(seg) >= 6 and abs(float(np.mean(seg[-3:])) - float(np.mean(seg[-6:-3]))) < 0.05 * abs(dy) and moved
        if not settled: unsettled += 1; continue
        n = (seg - y0) / dy; i10 = np.argmax(n >= 0.1); i90 = np.argmax(n >= 0.9)
        row = {"at_s": round(float(a * ts), 3), "input_step": round(du, 4), "settled_gain": round(dy / du, 4)}
        if n[i90] >= 0.9 and n[i10] >= 0.1 and i90 >= i10: row["rise_time_10_90_s"] = round(float((i90 - i10) * ts), 3)
        out.append(row)
    return out, unsettled


def study_io(u, y, ts, u_val=None, y_val=None):
    u = np.asarray(u, float); y = np.asarray(y, float)
    if u_val is None: u_val, y_val = u, y
    best = None; table = []
    for na in (1, 2, 3):
        for nb in (1, 2, 3):
            th = _fit(u, y, na, nb)
            fit = _fitpct(np.asarray(y_val, float), _sim(th, np.asarray(u_val, float), na, nb, np.asarray(y_val, float)))
            table.append({"na": na, "nb": nb, "heldout_fit_percent": round(fit, 1)})
            if best is None or fit > best[0]: best = (fit, na, nb, th)
    fit, na, nb, th = best
    res = y[max(na, nb):] - _sim(th, u, na, nb, y)[max(na, nb):]
    steps, unsettled = measured_steps(u, y, ts)
    dc = float(np.sum(th[na:]) / (1.0 + np.sum(th[:na]))) if abs(1.0 + np.sum(th[:na])) > 1e-9 else None
    g = np.array([s["settled_gain"] for s in steps])
    rises = [s["rise_time_10_90_s"] for s in steps if "rise_time_10_90_s" in s]
    verdict = "strong linear description" if fit >= 90 else ("weak linear description — likely nonlinear and/or noisy; a single transfer function would mislead" if fit < 50 else "moderate linear description")
    return {"samples": int(len(u)), "sample_period_s": ts, "best_arx": {"na": na, "nb": nb, "heldout_fit_percent": round(fit, 1), "residual_std": round(float(res.std()), 5),
            "discrete_poles_abs": [round(float(abs(p)), 3) for p in np.roots(np.r_[1.0, th[:na]])]}, "arx_fits": table, "linearity_verdict": verdict,
            "dc_gain_from_best_arx": round(dc, 4) if dc is not None else None,
            "measured_steps": {"settled_count": len(steps), "unsettled_count": unsettled, "note": "gain / rise time come only from steps whose output settled within the hold", "settled_gain_median": round(float(np.median(g)), 4) if g.size else None, "settled_gain_cv": round(float(g.std() / abs(g.mean())), 3) if g.size > 1 and abs(g.mean()) > 1e-9 else None,
                               "settled_gain_min_max": [round(float(g.min()), 3), round(float(g.max()), 3)] if g.size else None, "rise_time_10_90_s_median": round(float(np.median(rises)), 3) if rises else None, "rise_times_measured": len(rises),
                               "examples": steps[:6]},
            "not_computed": ["nonlinear model structures", "frequency response", "closed-loop identification", "delays beyond one sample"]}


def study(path):
    z = np.load(path)
    return study_io(z["u"], z["y"], float(z["ts"]), z["u_val"] if "u_val" in z.files else None, z["y_val"] if "y_val" in z.files else None)
