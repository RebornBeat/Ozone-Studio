import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import imu

D = os.path.expanduser("~/ozone-data/real/imu/")

class T(unittest.TestCase):
    @unittest.skipUnless(os.path.exists(D + "uci_walking.csv"), "real UCI HAR recordings not present")
    def test_real_activities(self):
        w = imu.study(D + "uci_walking.csv")
        self.assertLess(w["static_share"], 0.2, "real walking is not static (the relative-threshold version said 100 %)")
        self.assertIsNone(w["accel_magnitude_at_rest"], "no static samples: at-rest values are not computed")
        self.assertTrue(1.2 <= w["motion_dominant_hz_0p3_to_6"] <= 3.0, w["motion_dominant_hz_0p3_to_6"])   # human gait cadence
        for name in ("sitting", "standing", "laying"):
            r = imu.study(D + f"uci_{name}.csv")
            self.assertGreater(r["static_share"], 0.7, name)
            self.assertAlmostEqual(r["accel_magnitude_at_rest"], 9.81, delta=0.5, msg=name)    # gravity (uncalibrated MEMS scale error ~3 % measured)
            self.assertAlmostEqual(r["allan_gyro_x"]["taus_s"][0], 0.02, places=3)             # first tau = one sample period at 50 Hz
        # the device orientation differs between standing and laying (gravity roll/pitch)
        a, b = imu.study(D + "uci_standing.csv"), imu.study(D + "uci_laying.csv")
        self.assertGreater(abs(a["pitch_deg_if_static"] - b["pitch_deg_if_static"]) + abs(a["roll_deg_if_static"] - b["roll_deg_if_static"]), 40)

if __name__ == "__main__":
    unittest.main()
