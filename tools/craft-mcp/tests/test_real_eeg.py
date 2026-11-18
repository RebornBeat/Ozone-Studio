import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import eeg_spectral as E

ROOT = os.path.join(os.path.dirname(__file__), "..", "..", "cerebrix-mcp", "data", "sentdex_extracted", "model_data", "data")

class T(unittest.TestCase):
    def test_structure_flags(self):
        rng = np.random.default_rng(1)
        a = rng.gamma(2.0, 1.0, (250, 16, 60))
        a[:, 5, :] *= 6                      # an outlier channel
        a[:, :, 10] += 5                     # an alpha-ish peak at bin 10
        r = E.study_array(a)
        self.assertEqual(r["dominant_bin_1_to_45"], 10)
        self.assertTrue(r["assumption_evidence"]["peak_in_alpha_8_13"])
        self.assertEqual([o["channel"] for o in r["outlier_channels"]], [5])
        self.assertTrue(r["frames_are_independent"])

    def test_smoothed_frames_are_flagged_not_independent(self):
        rng = np.random.default_rng(2)
        base = rng.gamma(2.0, 1.0, (250 + 40, 4, 60))
        a = np.stack([base[i:i + 40].mean(0) for i in range(250)])   # sliding mean = overlapping windows
        self.assertFalse(E.study_array(a)["frames_are_independent"])

    @unittest.skipUnless(os.path.isdir(ROOT), "real Sentdex data not present")
    def test_real_file_and_contrast(self):
        import glob
        f = sorted(glob.glob(os.path.join(ROOT, "left", "*.npy")))[0]
        r = E.study(f)
        self.assertEqual(r["shape"], [250, 16, 60])
        self.assertFalse(r["frames_are_independent"], "real frames are heavily smoothed")
        c = E.contrast(ROOT, n=30, shuffles=60)
        self.assertIn("left_vs_right", c["pairs"])

    @unittest.skipUnless(os.path.isdir(ROOT), "real Sentdex data not present")
    def test_real_sessions_are_found_and_pooled_results_are_not_the_only_truth(self):
        c = E.session_contrast(ROOT, shuffles=40)
        self.assertEqual(c["sessions"], 32)
        self.assertEqual(c["single_label_sessions"], 6)
        self.assertGreater(c["label_transitions_in_time_order"], 100)
        self.assertLess(c["label_transitions_in_time_order"], 400, "labels come in runs, not random order")
        self.assertFalse(c["pairs"]["left_vs_right"]["exceeds_chance_p95"], "left vs right band power is not distinguishable from chance within sessions")

if __name__ == "__main__":
    unittest.main()
