import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import hyper

REAL = os.path.expanduser("~/ozone-data/real/hyper/indian_pines.npz")

class T(unittest.TestCase):
    def test_missing_wavelengths_degrade_honestly(self):
        rng = np.random.default_rng(0)
        r = hyper.study_cube(rng.random((12, 12, 20)) + 1.0)
        self.assertIn("absent", str(r["wavelengths"]))
        self.assertIsNone(r["ndvi"]); self.assertNotIn("wavelength_range_nm", r)

    @unittest.skipUnless(os.path.exists(REAL), "real Indian Pines cube not present")
    def test_real_indian_pines_class_structure_matches_the_literature(self):
        r = hyper.study(REAL)
        self.assertEqual(r["shape"], [145, 145, 200])
        c = r["class_separability"]
        self.assertEqual(c["classes"], 16)
        crops = {"Corn-notill", "Corn-mintill", "Corn", "Soybean-notill", "Soybean-mintill", "Soybean-clean"}
        similar = {n for a, b, _ in c["most_similar_pairs_deg"] for n in (a, b)}
        self.assertTrue(similar <= crops, f"the most confusable classes are the corn / soybean tillage classes: {similar}")
        distinct = {n for a, b, _ in c["most_different_pairs_deg"] for n in (a, b)}
        self.assertIn("Stone-Steel-Towers", distinct)

if __name__ == "__main__":
    unittest.main()
