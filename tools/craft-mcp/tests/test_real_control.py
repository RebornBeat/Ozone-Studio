import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import ctrl, ctrl_io

CED = os.path.expanduser("~/ozone-data/real/control/ced_all.npz")

class T(unittest.TestCase):
    def test_known_linear_system_is_recovered_from_raw_data(self):
        rng = np.random.default_rng(0); Ts = 0.02
        u = np.repeat(rng.uniform(-1, 1, 30), 60); y = np.zeros(len(u)); a = np.exp(-Ts / 0.1)
        for k in range(1, len(u)): y[k] = a * y[k - 1] + (1 - a) * 2.0 * u[k - 1]
        y += rng.normal(0, 0.005, len(y))
        r = ctrl_io.study_io(u, y, Ts)
        self.assertGreater(r["best_arx"]["heldout_fit_percent"], 90); self.assertTrue(r["linearity_verdict"].startswith("strong"))
        m = r["measured_steps"]
        self.assertGreater(m["settled_count"], 10)
        self.assertAlmostEqual(m["settled_gain_median"], 2.0, delta=0.1)
        self.assertAlmostEqual(m["rise_time_10_90_s_median"], 2.2 * 0.1, delta=0.04)   # 10-90 % of a first order = 2.197 tau
        self.assertAlmostEqual(r["dc_gain_from_best_arx"], 2.0, delta=0.1)

    def test_short_holds_are_not_called_settled(self):
        rng = np.random.default_rng(1); Ts = 0.02
        u = np.repeat(rng.uniform(-1, 1, 60), 8); y = np.zeros(len(u)); a = np.exp(-Ts / 0.1)
        for k in range(1, len(u)): y[k] = a * y[k - 1] + (1 - a) * 2.0 * u[k - 1]
        m = ctrl_io.study_io(u, y + rng.normal(0, 0.005, len(y)), Ts)["measured_steps"]
        self.assertGreater(m["unsettled_count"], m["settled_count"], "8 samples = 1.6 tau: not settled (the first version reported gain 1.49 for a true 2)")

    @unittest.skipUnless(os.path.exists(CED), "real Coupled Electric Drives data not present")
    def test_real_coupled_electric_drives_is_flagged_nonlinear(self):
        d = np.load(CED)
        r = ctrl_io.study_io(d["u0"], d["y0"], 0.02, d["u1"], d["y1"])
        self.assertLess(r["best_arx"]["heldout_fit_percent"], 50)
        self.assertTrue(r["linearity_verdict"].startswith("weak"))

    @unittest.skipUnless(os.path.exists(CED), "real Coupled Electric Drives data not present")
    def test_study_step_metrics_agree_with_the_direct_discrete_recursion_on_a_model_identified_from_real_data(self):
        d = np.load(CED); Ts = 0.02
        th = ctrl_io._fit(d["u0"], d["y0"], 2, 2); na = 2
        Az = np.r_[1, th[:na]]; Bz = np.r_[0, th[na:]]
        N = 400; yd = np.zeros(N)
        for k in range(N): yd[k] = sum(-Az[i] * (yd[k - i] if k - i >= 0 else 0) for i in range(1, na + 1)) + sum(Bz[i] * (1.0 if k - i >= 0 else 0) for i in range(1, 3))
        t = np.arange(N) * Ts; f = yd[-1]
        truth_rise = t[np.argmax(yd >= 0.9 * f)] - t[np.argmax(yd >= 0.1 * f)]
        a = Ts / 2
        def to_s(c):
            n = len(c) - 1; tot = np.zeros(n + 1)
            for i, ci in enumerate(c):
                p = np.array([1.0])
                for _ in range(i): p = np.convolve(p, [-a, 1.0])
                for _ in range(n - i): p = np.convolve(p, [a, 1.0])
                tot[n + 1 - len(p):] += ci * p
            return tot
        r = ctrl.study_tf(list(to_s(Bz)), list(to_s(Az)), loop="plant")["step"]
        self.assertAlmostEqual(r["final_value"], f, delta=0.01)
        self.assertAlmostEqual(r["rise_time_10_90"], truth_rise, delta=Ts + 1e-9)

if __name__ == "__main__":
    unittest.main()
