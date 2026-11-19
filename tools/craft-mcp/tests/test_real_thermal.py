import glob, os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import thermal

D = os.path.expanduser("~/ozone-data/real/thermal/tids_temps/")

class T(unittest.TestCase):
    def test_two_class_split_recovers_a_large_warm_subject_that_3_sigma_misses(self):
        rng = np.random.default_rng(0); img = rng.normal(22.0, 0.3, (200, 240)); img[40:160, 60:200] += 15.0     # warm subject ~58 % of the frame
        r = thermal.study_matrix(img)
        self.assertEqual(r["hot_spots"]["count"], 0, "the 3-sigma rule finds nothing (the real-data defect)")
        w = r["warm_region"]
        self.assertAlmostEqual(w["warm_area_share"], 120 * 140 / (200 * 240), delta=0.02)
        self.assertGreater(w["separation"], 0.5); self.assertAlmostEqual(w["delta_t_warm_vs_cool_c"], 15.0, delta=0.5)

    @unittest.skipUnless(glob.glob(D + "*.npy"), "real TIDS thermograms not present")
    def test_real_flir_thermograms(self):
        files = sorted(glob.glob(D + "*.npy"))[:12]
        for f in files:
            Tm = np.load(f).astype(float)
            self.assertTrue(0.0 < Tm.min() and Tm.max() < 45.0, f"{os.path.basename(f)}: physically plausible temperatures {Tm.min():.1f}..{Tm.max():.1f}")
            r = thermal.study_matrix(Tm)
            w = r["warm_region"]
            self.assertGreater(w["warm_area_share"], 0.1); self.assertGreater(w["delta_t_warm_vs_cool_c"], 3.0)

if __name__ == "__main__":
    unittest.main()
