import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import depth

Z = os.path.expanduser("~/ozone-data/real/depth/teddy_relative_depth.npy")

class T(unittest.TestCase):
    def test_noise_estimator_recovers_known_gaussian_noise_on_a_smooth_ramp(self):
        rng = np.random.default_rng(0); y, x = np.mgrid[0:200, 0:240]
        base = 50.0 + 0.05 * x + 0.03 * y
        for sigma in (0.2, 0.5):
            r = depth.study_depth(base + rng.normal(0, sigma, base.shape))
            self.assertAlmostEqual(r["local_noise_std"]["sigma_depth_units"], sigma, delta=0.15 * sigma)

    @unittest.skipUnless(os.path.exists(Z), "real Middlebury Teddy depth not present")
    def test_real_scene_structure_is_not_noise_and_injected_noise_is_recovered(self):
        z = np.load(Z)
        clean = depth.study_depth(z)
        self.assertAlmostEqual(clean["invalid_share"], 0.0202, places=3)               # the ground truth's own unknown pixels
        self.assertLess(clean["local_noise_std"]["sigma_depth_units"], 1.5, "ground truth has no noise (only 1/disparity quantisation)")
        self.assertGreater(clean["noise_vs_distance_residual_std_m"]["far"], 3.0, "the plane residual is scene structure (the old 'noise' number)")
        rng = np.random.default_rng(1); sigma = 1.0
        noisy = np.where(z > 0, z + rng.normal(0, sigma, z.shape), 0.0)
        est = depth.study_depth(noisy)["local_noise_std"]["sigma_depth_units"]
        self.assertAlmostEqual(est, np.hypot(sigma, clean["local_noise_std"]["sigma_depth_units"]), delta=0.2)

if __name__ == "__main__":
    unittest.main()
