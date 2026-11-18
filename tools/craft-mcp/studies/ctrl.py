"""Control-systems study — what control-theory courses teach a person to check, measured from a transfer function (numerator/denominator, continuous time; numpy).
Sources (web, 2026-11-18; university lecture notes + one industry blog): Illinois ECE486 lectures 4/6, Toronto Metropolitan "controlsystems" pressbook, CircuitBread time-response specs, Wikibooks
"Control Systems/System Metrics", Victoria XMUT315 lecture 7, MathWorks PID-tuning docs, MTU CM416, Ziegler-Nichols notes. They agree on: RISE TIME = 10 % -> 90 % of the final value; SETTLING TIME =
time to stay within a 2 % (or 5 %) band; PERCENT OVERSHOOT is relative to the steady-state value; STEADY-STATE ERROR = target minus final output; poles in the right half-plane = unstable, poles deep in the left
half-plane decay fast; GAIN MARGIN is read at the phase-crossover frequency (phase -180 deg), PHASE MARGIN at the gain-crossover frequency (|L| = 0 dB); rules of thumb phase margin ~45-60 deg and gain margin >= 6 dB
(the 45-60 deg guidance came from ONE blog — a rule of thumb, not a spec); Ziegler-Nichols is the classic PID tuning method (aggressive: GM 2, PM ~45 deg in the cited example).
Measured: poles + stability | unit-step response of the closed loop T = L/(1+L) (or of the given G itself): rise time, overshoot, 2 % settling time, final value, steady-state error | frequency sweep of the
open loop L: gain-crossover frequency, phase margin, phase-crossover frequency, gain margin.
NOT computed: Routh-Hurwitz / root-locus workflows, PID tuning (Ziegler-Nichols), discrete-time systems, delays, MIMO, nonlinear behaviour."""
import json, math
import numpy as np


def polyval_c(c, s):
    return np.polyval(c, s)


def step_response(num, den, t_end=None, n=20000):
    """unit-step response of num/den by state-space (controllable canonical) + matrix-exponential-free RK4 on a fine grid."""
    den = np.array(den, float); num = np.array(num, float)
    num = num / den[0]; den = den / den[0]
    order = len(den) - 1
    num = np.concatenate([np.zeros(order + 1 - len(num)), num])
    poles = np.roots(den)
    if t_end is None:
        slow = min((abs(p.real) for p in poles if abs(p.real) > 1e-9), default=1.0)
        t_end = min(max(8.0 / slow, 1.0), 1e4)
    D = num[0]
    A = np.zeros((order, order)); A[:-1, 1:] = np.eye(order - 1); A[-1, :] = -den[:0:-1]
    B = np.zeros(order); B[-1] = 1.0
    C = (num[:0:-1] - D * den[:0:-1])
    dt = t_end / n; x = np.zeros(order); y = np.empty(n + 1); y[0] = D
    for k in range(n):
        f = lambda x: A @ x + B
        k1 = f(x); k2 = f(x + dt / 2 * k1); k3 = f(x + dt / 2 * k2); k4 = f(x + dt * k3)
        x = x + dt / 6 * (k1 + 2 * k2 + 2 * k3 + k4); y[k + 1] = C @ x + D
    return np.linspace(0, t_end, n + 1), y


def time_metrics(t, y):
    fin = float(y[-1])
    r = {"final_value": round(fin, 5), "steady_state_error": round(1.0 - fin, 5)}
    if abs(fin) < 1e-9: return r
    s = np.sign(fin)
    yy = y * s; f = abs(fin)
    try:
        t10 = t[np.argmax(yy >= 0.1 * f)]; t90 = t[np.argmax(yy >= 0.9 * f)]
        r["rise_time_10_90"] = round(float(t90 - t10), 4)
    except Exception: pass
    r["overshoot_percent"] = round(float(max(0.0, (yy.max() - f) / f * 100)), 3)
    out = np.where(np.abs(yy - f) > 0.02 * f)[0]
    r["settling_time_2pct"] = round(float(t[out[-1] + 1]), 4) if out.size and out[-1] + 1 < len(t) else 0.0
    return r


def margins(num, den):
    w = np.logspace(-4, 4, 200001)
    L = np.polyval(num, 1j * w) / np.polyval(den, 1j * w)
    mag = np.abs(L); ph = np.unwrap(np.angle(L)) * 180 / math.pi
    out = {}
    idx = np.where((mag[:-1] - 1) * (mag[1:] - 1) < 0)[0]
    if idx.size:
        i = idx[0]; out["gain_crossover_rad_s"] = round(float(w[i]), 4); out["phase_margin_deg"] = round(float(180 + ph[i]), 2)
    idx = np.where((ph[:-1] + 180) * (ph[1:] + 180) < 0)[0]
    if idx.size:
        i = idx[0]; out["phase_crossover_rad_s"] = round(float(w[i]), 4); out["gain_margin_db"] = round(float(-20 * math.log10(mag[i])), 2)
    else:
        out["gain_margin_db"] = "infinite (phase never reaches -180 deg)"
    return out


def study_tf(num, den, loop="closed_from_open"):
    poles = np.roots(den)
    r = {"poles": [[round(float(p.real), 4), round(float(p.imag), 4)] for p in poles], "open_loop_stable": bool(all(p.real < 0 for p in poles))}
    if loop == "closed_from_open":
        n = np.array(num, float); d = np.array(den, float)
        dn = max(len(d) - len(n), 0); n = np.concatenate([np.zeros(dn), n]); cl_den = d + np.concatenate([np.zeros(len(d) - len(n)), n]) if len(n) <= len(d) else None
        cl_poles = np.roots(cl_den)
        r["closed_loop_poles"] = [[round(float(p.real), 4), round(float(p.imag), 4)] for p in cl_poles]
        r["closed_loop_stable"] = bool(all(p.real < 0 for p in cl_poles))
        r["margins"] = margins(num, den)
        if r["closed_loop_stable"]:
            t, y = step_response(n, cl_den); r["step_closed_loop"] = time_metrics(t, y)
    else:
        t, y = step_response(num, den); r["step"] = time_metrics(t, y)
    return r


def study(path):
    with open(path, encoding="utf8") as fh: j = json.load(fh)
    r = study_tf(j["num"], j["den"], j.get("loop", "closed_from_open"))
    r["not_computed"] = ["Routh-Hurwitz / root locus workflows", "PID tuning (Ziegler-Nichols)", "discrete-time systems", "delays", "MIMO", "nonlinear behaviour"]
    return r
