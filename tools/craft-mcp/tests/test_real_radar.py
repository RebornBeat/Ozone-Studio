import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import radar_raw as R

D = os.path.expanduser("~/ozone-data/real/radar/raw/set1")
REF = os.path.join(D, "reference_zip/set1/reference/S1-REF2_2026-10-07/Pulse.txt")

class Formula(unittest.TestCase):
    def test_range_axis_and_displacement_constants(self):
        cfg = {"fs": 2.6e6, "slope": 97.44e12, "samples": 80, "f0": 60.25e9}
        r = R.range_axis(cfg, 256)
        self.assertAlmostEqual(r[1], R.C * 2.6e6 / (2 * 97.44e12 * 256), places=9)
        self.assertAlmostEqual(R.C / cfg["f0"] * 1e3, 4.976, places=2)     # ~5 mm wavelength

    def test_a_planted_beat_lands_in_the_expected_range_bin(self):
        cfg = {"fs": 2.6e6, "slope": 97.44e12, "samples": 80, "f0": 60.25e9}
        rng = 1.5
        fb = 2 * cfg["slope"] * rng / R.C
        n = np.arange(80)
        x = np.exp(2j * np.pi * fb * n / cfg["fs"])[None, None, :]
        P = np.abs(R.range_fft(x, 256))[0, 0]
        r = R.range_axis(cfg, 256)
        self.assertLess(abs(r[int(np.argmax(P))] - rng), 0.03)

@unittest.skipUnless(os.path.exists(os.path.join(D, "S1-R32_seated_0deg_1.0m_cfgB_Raw_0.bin")) and os.path.exists(REF), "real radar data not downloaded")
class Real(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.res = {}
        for rid, name in (("R32", "S1-R32_seated_0deg_1.0m_cfgB"), ("R33", "S1-R33_seated_0deg_1.5m_cfgB"), ("R34", "S1-R34_seated_0deg_2.0m_cfgB")):
            cls.res[rid] = R.study(os.path.join(D, name + "_Raw_0.bin"))

    def test_layout_is_decided_by_the_data_and_is_sharp(self):
        for k, r in cls_items(self.res):
            self.assertGreater(max(r["layout_sharpness"].values()), 20, (k, r["layout_sharpness"]))

    def test_chest_range_is_inside_dartscopes_own_range_for_1m_and_1_5m(self):
        # independent cross-check: DARTscope's quick-check target range p05-p95 (NOT the protocol distance)
        for k in ("R32", "R33"):
            r = self.res[k]; lo, hi = r["dartscope_quick_check"]["range_p05_p95_m"]
            self.assertTrue(lo - 0.05 <= r["chest"]["range_m"] <= hi + 0.05, (k, r["chest"]["range_m"], lo, hi))

    @unittest.expectedFailure
    def test_KNOWN_DISAGREEMENT_chest_range_at_2m(self):
        # real-data finding recorded, not tuned away: at the 2 m recording the chest bin chosen from the radar alone (1.73 m) is ~0.3 m nearer than DARTscope's 2.05-2.25 m
        r = self.res["R34"]; lo, hi = r["dartscope_quick_check"]["range_p05_p95_m"]
        self.assertTrue(lo - 0.05 <= r["chest"]["range_m"] <= hi + 0.05, (r["chest"]["range_m"], lo, hi))

    def test_heart_rate_agrees_with_the_ppg_pulse_far_above_chance(self):
        for k in ("R32", "R33", "R34"):
            ref = self.res[k]["reference"]
            self.assertGreaterEqual(ref["windows_compared"], 10)
            self.assertGreater(ref["heart_within_3bpm_share"], 3 * ref["chance_within_3bpm_share_of_the_1.7bpm_wide_band"], (k, ref))

    def test_respiration_is_in_the_paced_breathing_band(self):
        for k, r in cls_items(self.res):
            self.assertTrue(6 <= r["respiration_bpm_median"] <= 30, (k, r["respiration_bpm_median"]))

def cls_items(d): return d.items()

if __name__ == "__main__":
    unittest.main()
